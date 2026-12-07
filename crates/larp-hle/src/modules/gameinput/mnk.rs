//! Mouse and keyboard as a pad, from `bindings.ini` (`LARP_MNK_BINDINGS`,
//! the file's path; unset or a file that does not read: off). Ported from
//! Darner's `mnk.rs` (v2026.12.04.01): keys and mouse buttons press the
//! pad's buttons, triggers and left stick as the file binds them; the
//! mouse's motion is the right stick (the cursor kept at the window's
//! centre and hidden while the game window has the focus); each wheel notch
//! is a short press of `WheelUp` or `WheelDown`.
//!
//! Keys are read from the keyboard state the poll already has, so the F10
//! menu, which takes the keys while open, takes these too; the mouse's look
//! rests while it is open.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::menumouse::UiMode;
use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP,
    VIEW, X, Y,
};

/// The settings menu (F10) takes the input: the mouse rests and the cursor
/// is left free. Set by the poll (`menu_input`).
pub(super) static MENU_OPEN: AtomicBool = AtomicBool::new(false);

/// Whether `vk` names a mouse button (`Mouse1`..`Mouse5` are the virtual
/// keys 1, 2, 4, 5 and 6).
fn is_mouse_button(vk: u8) -> bool {
    matches!(vk, 1..=6)
}

/// The mouse buttons the window's message loop has seen down, a bit per
/// virtual key: a press the 8 ms poll races with is still seen, and a
/// release is the real button-up.
static LATCHED: AtomicU32 = AtomicU32::new(0);

fn latched(vk: u8) -> bool {
    LATCHED.load(Relaxed) & (1 << vk) != 0
}

/// Forgets every button: the focus is gone, so no button-up is coming.
pub(crate) fn forget_buttons() {
    LATCHED.store(0, Relaxed);
}

/// A mouse message from the window's loop. Returns whether it was a button's.
pub(crate) fn note_button(message: u32, wparam: usize) -> bool {
    let (vk, held) = match message {
        wm::WM_LBUTTONDOWN => (1u8, true),
        wm::WM_LBUTTONUP => (1u8, false),
        wm::WM_RBUTTONDOWN => (2, true),
        wm::WM_RBUTTONUP => (2, false),
        wm::WM_MBUTTONDOWN => (4, true),
        wm::WM_MBUTTONUP => (4, false),
        // The high word of `wparam`: XBUTTON1 is Mouse4, XBUTTON2 Mouse5.
        wm::WM_XBUTTONDOWN | wm::WM_XBUTTONUP => {
            let which = ((wparam >> 16) & 0xffff) as u16;
            (if which == 2 { 6 } else { 5 }, message == wm::WM_XBUTTONDOWN)
        }
        _ => return false,
    };
    if held {
        LATCHED.fetch_or(1 << vk, Relaxed);
    } else {
        LATCHED.fetch_and(!(1 << vk), Relaxed);
    }
    true
}

const BUTTONS: &[(&str, u32)] = &[
    ("A", A),
    ("B", B),
    ("X", X),
    ("Y", Y),
    ("LB", LEFT_SHOULDER),
    ("RB", RIGHT_SHOULDER),
    ("LS", LEFT_STICK),
    ("RS", RIGHT_STICK),
    ("Menu", MENU),
    ("View", VIEW),
    ("DpadUp", UP),
    ("DpadDown", DOWN),
    ("DpadLeft", LEFT),
    ("DpadRight", RIGHT),
];
/// The triggers, the left stick's four ways and the right stick's (look,
/// beside the mouse).
const AXES: [&str; 10] =
    ["LT", "RT", "MoveLeft", "MoveRight", "MoveDown", "MoveUp", "LookLeft", "LookRight", "LookDown", "LookUp"];

/// The wheel as two pseudo virtual keys (0x0E and 0x0F are unassigned).
const WHEEL_UP: u8 = 0x0E;
const WHEEL_DOWN: u8 = 0x0F;
/// One notch, as `WM_MOUSEWHEEL` counts.
const WHEEL_DELTA: i32 = 120;
/// A notch presses its key this long, then lets go this long.
const WHEEL_PULSE_MS: u64 = 70;
const WHEEL_GAP_MS: u64 = 40;
/// Notches waiting, at most.
const WHEEL_QUEUE_MAX: usize = 16;

/// Wheel deltas as presses: each whole notch one short press, one after
/// another.
#[derive(Default)]
struct Wheel {
    /// Delta short of a whole notch.
    rest: i32,
    queue: VecDeque<u8>,
    /// The key being pressed, and until when (ms).
    now: Option<(u8, u64)>,
    /// No new press before this (ms).
    free_at: u64,
}

impl Wheel {
    /// A delta (positive: up); a turn the other way drops what was left.
    fn scroll(&mut self, delta: i32) {
        if delta != 0 && self.rest != 0 && (delta < 0) != (self.rest < 0) {
            self.rest = 0;
        }
        self.rest = self.rest.saturating_add(delta);
        let key = if self.rest > 0 { WHEEL_UP } else { WHEEL_DOWN };
        let n = (self.rest / WHEEL_DELTA).unsigned_abs() as usize;
        self.rest %= WHEEL_DELTA;
        for _ in 0..n {
            if self.queue.len() < WHEEL_QUEUE_MAX {
                self.queue.push_back(key);
            }
        }
    }

    /// The pseudo key pressed at `ms`, if any.
    fn poll(&mut self, ms: u64) -> Option<u8> {
        if let Some((key, until)) = self.now {
            if ms < until {
                return Some(key);
            }
            self.now = None;
            self.free_at = until + WHEEL_GAP_MS;
        }
        if ms >= self.free_at
            && let Some(key) = self.queue.pop_front()
        {
            self.now = Some((key, ms + WHEEL_PULSE_MS));
            return Some(key);
        }
        None
    }
}

fn wheel() -> MutexGuard<'static, Wheel> {
    static WHEEL: OnceLock<Mutex<Wheel>> = OnceLock::new();
    WHEEL.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// A `WM_MOUSEWHEEL` delta from the window procedure: counted while mouse
/// and keyboard is on, the window has the focus and F10 is closed.
pub(crate) fn wheel_scroll(hwnd: HWND, delta: i32) {
    if enabled() && !MENU_OPEN.load(Relaxed) && unsafe { wm::GetForegroundWindow() } == hwnd {
        wheel().scroll(delta);
    }
}

/// The native look's settings (`crate::mouselook`): `NativeAim` (1, or 0
/// for the right stick only), `AimSensitivity` (radians per mouse count,
/// unset: 0.0015), `InvertY` (0 or 1) and `MenuMouse` (1, or 0 for the
/// pad's way on menus and the map).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AimSettings {
    pub native: bool,
    pub sensitivity: Option<f32>,
    pub invert_y: bool,
    pub menus: bool,
}

impl Default for AimSettings {
    fn default() -> Self {
        Self { native: true, sensitivity: None, invert_y: false, menus: true }
    }
}

/// The native look's settings; `None` while mouse and keyboard is off.
pub(crate) fn aim_settings() -> Option<AimSettings> {
    config().map(|b| b.aim)
}

fn flag(input: &str) -> Option<bool> {
    match input.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

struct Bindings {
    buttons: Vec<(u8, u32)>,
    /// `DpadDown+X = C`: a key that presses buttons one after the other
    /// (each `ComboStep` after the one before), all held to the end.
    combos: Vec<(u8, Vec<u32>)>,
    axes: [Vec<u8>; 10],
    sensitivity: f32,
    /// Keys that sprint: the left stick clicked as the player starts moving with one held.
    sprint: Vec<u8>,
    sprint_mode: SprintMode,
    aim: AimSettings,
    /// `LookSpeed`: the mouse's turn speed, a factor (1: as set).
    look_speed: f32,
    /// `AimSpeed`: the same while aiming (the LT keys held, on foot).
    aim_speed: f32,
    /// `ComboStep` and `ComboHold` in milliseconds ([`combos`]).
    combo_step: u32,
    combo_hold: u32,
}

fn key(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0]);
    }
    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16).ok().filter(|v| *v > 0 && *v < 255);
    }
    Some(match name.as_str() {
        "MOUSE1" => 1,
        "MOUSE2" => 2,
        "MOUSE3" => 4,
        "MOUSE4" => 5,
        "MOUSE5" => 6,
        "WHEELUP" => WHEEL_UP,
        "WHEELDOWN" => WHEEL_DOWN,
        "BACKSPACE" => 8,
        "TAB" => 9,
        "ENTER" => 13,
        "SHIFT" => 16,
        "CTRL" => 17,
        "ALT" => 18,
        "LSHIFT" => 0xA0,
        "RSHIFT" => 0xA1,
        "LCTRL" => 0xA2,
        "RCTRL" => 0xA3,
        "LALT" => 0xA4,
        "RALT" => 0xA5,
        "ESC" => 27,
        "SPACE" => 32,
        "LEFT" => 37,
        "UP" => 38,
        "RIGHT" => 39,
        "DOWN" => 40,
        _ => return None,
    })
}

fn parse(file: &str) -> Result<Bindings, String> {
    let mut b = Bindings { buttons: Vec::new(), combos: Vec::new(), axes: Default::default(), sensitivity: 0.045, sprint: Vec::new(), sprint_mode: SprintMode::default(), aim: AimSettings::default(), look_speed: 1.0, aim_speed: 1.0, combo_step: COMBO_STEP_DEFAULT, combo_hold: COMBO_HOLD_DEFAULT };
    for (i, line) in file.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let err = || format!("line {}: {}", i + 1, line);
        let (out, input) = line.split_once('=').ok_or_else(err)?;
        let out = out.trim();
        if out.eq_ignore_ascii_case("Sensitivity") {
            b.sensitivity =
                input.trim().parse::<f32>().ok().filter(|s| s.is_finite() && *s > 0.0).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("AimSensitivity") {
            b.aim.sensitivity = Some(
                input.trim().parse::<f32>().ok().filter(|s| s.is_finite() && *s > 0.0).ok_or_else(err)?,
            );
            continue;
        }
        if out.eq_ignore_ascii_case("ComboStep") || out.eq_ignore_ascii_case("ComboHold") {
            let ms = input.trim().parse::<u32>().ok().filter(|ms| (10..=2000).contains(ms)).ok_or_else(err)?;
            if out.eq_ignore_ascii_case("ComboStep") { b.combo_step = ms } else { b.combo_hold = ms }
            continue;
        }
        if out.eq_ignore_ascii_case("LookSpeed") || out.eq_ignore_ascii_case("AimSpeed") {
            let speed = input.trim().parse::<f32>().ok().filter(|s| s.is_finite() && *s > 0.0).ok_or_else(err)?;
            let speed = speed.clamp(0.05, 20.0);
            if out.eq_ignore_ascii_case("LookSpeed") { b.look_speed = speed } else { b.aim_speed = speed }
            continue;
        }
        if out.eq_ignore_ascii_case("NativeAim") {
            b.aim.native = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("MenuMouse") {
            b.aim.menus = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("SprintMode") {
            b.sprint_mode = SprintMode::parse(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("InvertY") {
            b.aim.invert_y = flag(input).ok_or_else(err)?;
            continue;
        }
        let keys = input.split(',').map(|k| key(k).ok_or_else(err)).collect::<Result<Vec<_>, _>>()?;
        if out.eq_ignore_ascii_case("Sprint") {
            b.sprint.extend(keys);
        } else if out.contains('+') {
            let bits = out
                .split('+')
                .map(|part| BUTTONS.iter().find(|(name, _)| name.eq_ignore_ascii_case(part.trim())).map(|(_, bit)| *bit))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(err)?;
            b.combos.extend(keys.into_iter().map(|k| (k, bits.clone())));
        } else if let Some((_, bit)) = BUTTONS.iter().find(|(name, _)| name.eq_ignore_ascii_case(out)) {
            b.buttons.extend(keys.into_iter().map(|k| (k, *bit)));
        } else {
            let index = AXES.iter().position(|s| s.eq_ignore_ascii_case(out)).ok_or_else(err)?;
            b.axes[index].extend(keys);
        }
    }
    Ok(b)
}

/// `LookSpeed` and `AimSpeed` as they are now: bindings.ini is looked at
/// once a second and read again when it changed, so the two can be tuned
/// while the game runs (the rest is read once).
struct Speeds {
    checked: Option<Instant>,
    modified: Option<std::time::SystemTime>,
    look: f32,
    aim: f32,
}

static SPEEDS: Mutex<Speeds> = Mutex::new(Speeds { checked: None, modified: None, look: 1.0, aim: 1.0 });
/// The player aimed at the last poll (the LT keys held, on foot).
static AIMING: AtomicBool = AtomicBool::new(false);

fn speeds(b: &Bindings, now: Instant) -> (f32, f32) {
    let mut s = SPEEDS.lock().unwrap_or_else(|e| e.into_inner());
    if s.checked.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
        return (s.look, s.aim);
    }
    let first = s.checked.is_none();
    s.checked = Some(now);
    let Some(file) = std::env::var_os("LARP_MNK_BINDINGS") else { return (s.look, s.aim) };
    let modified = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    if first {
        (s.modified, s.look, s.aim) = (modified, b.look_speed, b.aim_speed);
    } else if modified.is_some() && modified != s.modified {
        s.modified = modified;
        match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| parse(&t)) {
            Ok(n) => {
                (s.look, s.aim) = (n.look_speed, n.aim_speed);
                set_combo_timing(&n);
                crate::mouselook::set_invert_y(n.aim.invert_y);
                tracing::info!("mouse speed: LookSpeed {} AimSpeed {} (bindings.ini changed)", s.look, s.aim);
            }
            Err(e) => tracing::warn!("mouse speed: kept, bindings.ini does not read: {e}"),
        }
    }
    (s.look, s.aim)
}

/// A mouse setting of the F10 menu's "Mouse & keys" page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MouseSetting {
    LookSpeed,
    AimSpeed,
    InvertY,
}

pub(crate) const MOUSE_SETTINGS: [MouseSetting; 3] = [MouseSetting::LookSpeed, MouseSetting::AimSpeed, MouseSetting::InvertY];

impl MouseSetting {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::LookSpeed => "LookSpeed",
            Self::AimSpeed => "AimSpeed",
            Self::InvertY => "InvertY",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::LookSpeed => "Mouse speed",
            Self::AimSpeed => "Mouse speed aiming",
            Self::InvertY => "Invert mouse up/down",
        }
    }

    pub(crate) fn about(self) -> &'static str {
        match self {
            Self::LookSpeed => "How fast the mouse turns the camera (LookSpeed in bindings.ini). 1.00 is normal, 0.50 half as fast, 2.00 twice as fast.",
            Self::AimSpeed => "The mouse speed while the right mouse button is held on foot (AimSpeed). The game's aiming zoom slows the mouse further on its own.",
            Self::InvertY => "Mouse up looks down (InvertY in bindings.ini).",
        }
    }

    /// `value` as the menu shows it.
    pub(crate) fn text(self, value: f32) -> String {
        match self {
            Self::InvertY => if value != 0.0 { "on" } else { "off" }.to_owned(),
            _ => format!("{value:.2}"),
        }
    }

    /// The value one step up (`up`) or down from `value`.
    pub(crate) fn step(self, value: f32, up: bool) -> f32 {
        match self {
            Self::InvertY => if value != 0.0 { 0.0 } else { 1.0 },
            _ => {
                let next = (value * 20.0).round() / 20.0 + if up { 0.05 } else { -0.05 };
                ((next * 20.0).round() / 20.0).clamp(0.05, 5.0)
            }
        }
    }
}

/// A mouse setting as it is now; `None` while mouse and keyboard is off.
pub(crate) fn mouse_value(setting: MouseSetting) -> Option<f32> {
    let b = config()?;
    let s = SPEEDS.lock().unwrap_or_else(|e| e.into_inner());
    let (look, aim) = if s.checked.is_some() { (s.look, s.aim) } else { (b.look_speed, b.aim_speed) };
    Some(match setting {
        MouseSetting::LookSpeed => look,
        MouseSetting::AimSpeed => aim,
        MouseSetting::InvertY => f32::from(u8::from(crate::mouselook::invert_y())),
    })
}

/// Sets a mouse setting at once and writes it to bindings.ini; the file's
/// path, or why it was not written (the setting holds for this run then).
pub(crate) fn save_mouse_value(setting: MouseSetting, value: f32) -> Result<std::path::PathBuf, String> {
    let b = config().ok_or("mouse and keyboard is off (no bindings.ini)")?;
    let mut s = SPEEDS.lock().unwrap_or_else(|e| e.into_inner());
    if s.checked.is_none() {
        (s.look, s.aim) = (b.look_speed, b.aim_speed);
        s.checked = Some(Instant::now());
    }
    match setting {
        MouseSetting::LookSpeed => s.look = value,
        MouseSetting::AimSpeed => s.aim = value,
        MouseSetting::InvertY => crate::mouselook::set_invert_y(value != 0.0),
    }
    let text = match setting {
        MouseSetting::InvertY => u8::from(value != 0.0).to_string(),
        _ => format!("{value:.2}"),
    };
    let path = std::path::PathBuf::from(std::env::var_os("LARP_MNK_BINDINGS").ok_or("no bindings.ini")?);
    let written = write_setting(&path, setting.key(), &text);
    // Not read back as a change of the file.
    s.modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    tracing::info!("mouse: {} = {text} (F10 menu)", setting.key());
    written.map(|()| path)
}

/// Whether `line` sets `key` (not in a comment).
fn sets(line: &str, key: &str) -> bool {
    line.split('#').next().and_then(|l| l.split_once('=')).is_some_and(|(out, _)| out.trim().eq_ignore_ascii_case(key))
}

/// `key = value` in the file at `path`: its line replaced (its comment
/// kept), or a line added after the mouse speeds; the rest as it was.
fn write_setting(path: &std::path::Path, key: &str, value: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let new = format!("{key} = {value}");
    if let Some(line) = lines.iter_mut().find(|l| sets(l, key)) {
        let comment = line.find('#').map(|i| format!("  {}", &line[i..])).unwrap_or_default();
        *line = new + &comment;
    } else {
        let at = ["AimSpeed", "LookSpeed"]
            .iter()
            .find_map(|k| lines.iter().position(|l| sets(l, k)))
            .map_or(lines.len(), |i| i + 1);
        lines.insert(at, new);
    }
    let mut out = lines.join(nl);
    out.push_str(nl);
    // Whole or not at all: the file is read again when it changes.
    let temp = path.with_extension("ini.tmp");
    std::fs::write(&temp, out).and_then(|()| std::fs::rename(&temp, path)).map_err(|e| e.to_string())
}

/// The key bindings in bindings.ini as `(button, keys)`, for the F10 menu;
/// empty while mouse and keyboard is off.
pub(crate) fn binding_lines() -> Vec<(String, String)> {
    let Some(file) = std::env::var_os("LARP_MNK_BINDINGS").filter(|_| config().is_some()) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    const SETTINGS: [&str; 9] =
        ["Sensitivity", "LookSpeed", "AimSpeed", "AimSensitivity", "NativeAim", "MenuMouse", "SprintMode", "InvertY", "Mouse"];
    text.lines()
        .filter_map(|l| l.split('#').next()?.split_once('='))
        .map(|(out, keys)| (out.trim().to_owned(), keys.trim().to_owned()))
        .filter(|(out, _)| !out.is_empty() && !SETTINGS.iter().any(|s| s.eq_ignore_ascii_case(out)))
        .collect()
}

/// The bindings, read once (`LARP_MNK_BINDINGS`); `None`: off.
fn config() -> Option<&'static Bindings> {
    static CONFIG: OnceLock<Option<Bindings>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let file = std::env::var_os("LARP_MNK_BINDINGS")?;
            match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|s| parse(&s)) {
                Ok(b) => {
                    tracing::info!(
                        file = %std::path::Path::new(&file).display(),
                        buttons = b.buttons.len(),
                        sensitivity = b.sensitivity,
                        sprint = ?b.sprint_mode,
                        look_speed = b.look_speed,
                        aim_speed = b.aim_speed,
                        "mouse and keyboard: on, as bindings.ini binds them"
                    );
                    set_combo_timing(&b);
                    Some(b)
                }
                Err(e) => {
                    tracing::warn!("mouse and keyboard: off, bindings.ini does not read: {e}");
                    None
                }
            }
        })
        .as_ref()
}

pub(crate) fn enabled() -> bool {
    config().is_some()
}

/// The cursor is hidden: mouse and keyboard on, F10 closed, the cursor held
/// at the window's centre for the look.
pub(crate) fn hides_cursor() -> bool {
    enabled() && !MENU_OPEN.load(Relaxed) && (crate::mouselook::captured() || mouse().centered)
}

#[derive(Default)]
struct Mouse {
    window: usize,
    velocity: [f32; 2],
    stick: [f32; 2],
    last: Option<Instant>,
    last_motion: Option<Instant>,
    centered: bool,
}

fn mouse() -> MutexGuard<'static, Mouse> {
    static STATE: OnceLock<Mutex<Mouse>> = OnceLock::new();
    STATE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// The cursor's displacement from the client area's centre, and the cursor
/// put back there; `None` without the focus, or with the cursor outside
/// the client area before the look has it.
fn recenter(hwnd: HWND, centered: bool) -> Option<[i32; 2]> {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut cursor = POINT { x: 0, y: 0 };
    // SAFETY: plain Win32 queries on a window of this process.
    unsafe {
        if wm::GetClientRect(hwnd, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
            return None;
        }
        let mut top_left = POINT { x: 0, y: 0 };
        let mut bottom_right = POINT { x: rect.right, y: rect.bottom };
        if windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut top_left) == 0
            || windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut bottom_right) == 0
            || wm::GetCursorPos(&mut cursor) == 0
            || wm::GetForegroundWindow() != hwnd
        {
            return None;
        }
        // Not pulled from the title bar or outside before the look has it.
        if !centered
            && (cursor.x < top_left.x || cursor.x >= bottom_right.x || cursor.y < top_left.y || cursor.y >= bottom_right.y)
        {
            return None;
        }
        let center = POINT {
            x: top_left.x + (bottom_right.x - top_left.x) / 2,
            y: top_left.y + (bottom_right.y - top_left.y) / 2,
        };
        let delta = [cursor.x - center.x, cursor.y - center.y];
        if delta != [0, 0] && wm::SetCursorPos(center.x, center.y) == 0 {
            return None;
        }
        Some(delta)
    }
}

impl Mouse {
    fn update_look(&mut self, delta: [i32; 2], now: Instant, elapsed: Duration, sensitivity: f32) {
        if delta != [0, 0] {
            self.last_motion = Some(now);
        }
        if self.last_motion.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(40)) {
            self.velocity = [0.0; 2];
            self.stick = [0.0; 2];
            return;
        }
        let seconds = elapsed.as_secs_f32().max(0.001);
        let weight = 1.0 - (-seconds / 0.020).exp();
        // Velocity filtered before it is limited: clamping bursts first
        // loses motion at low frame rates.
        for (v, d) in self.velocity.iter_mut().zip([delta[0] as f32, -(delta[1] as f32)]) {
            let target = d * sensitivity * 0.008 / seconds;
            *v += weight * (target - *v);
        }
        let length = self.velocity[0].hypot(self.velocity[1]);
        if length <= 0.001 {
            self.stick = [0.0; 2];
        } else {
            // Small movements past the controller's dead zone, direction kept.
            let gain = (0.24 + 0.76 * length.min(1.0)) / length;
            self.stick = self.velocity.map(|v| v * gain);
        }
    }
}

/// The pad mouse and keyboard make now, `keys` the keyboard's held keys as
/// the poll has them; `None` while off.
pub(super) fn sample(keys: &[KeyState]) -> Option<PadState> {
    let b = config()?;
    let mut m = mouse();
    // SAFETY: plain Win32 queries.
    let hwnd = unsafe { wm::GetForegroundWindow() };
    let mut pid = 0;
    unsafe { wm::GetWindowThreadProcessId(hwnd, &mut pid) };
    if MENU_OPEN.load(Relaxed) || hwnd.is_null() || pid != std::process::id() {
        crate::mouselook::set_captured(hwnd, false);
        *m = Mouse::default();
        *wheel() = Wheel::default();
        return Some(PadState::default());
    }
    if m.window != hwnd as usize {
        *m = Mouse { window: hwnd as usize, ..Default::default() };
    }
    // The title's look takes the mouse 1:1 in the world; on its menus the
    // cursor is free, and on the weapon wheel the mouse is the stick.
    let native = crate::mouselook::installed() && crate::mouselook::menu_or_paused().is_none();
    crate::mouselook::set_captured(hwnd, native);
    let native = native && !crate::mouselook::radial_wheel_active();
    let now = Instant::now();
    let (look_speed, aim_speed) = speeds(b, now);
    let speed = if AIMING.load(Relaxed) { aim_speed } else { look_speed };
    crate::mouselook::set_speed(speed);
    let elapsed = m.last.map_or(Duration::from_millis(8), |last| now.duration_since(last));
    if native {
        m.velocity = [0.0; 2];
        m.stick = [0.0; 2];
        m.centered = false;
        m.last = Some(now);
    } else if crate::mouselook::installed() && !crate::mouselook::captured() {
        // A menu: the cursor is the title's and the player's, not the look's.
        *m = Mouse { window: hwnd as usize, ..Default::default() };
    } else if elapsed >= Duration::from_millis(8) {
        let displacement = recenter(hwnd, m.centered);
        let delta = if m.centered { displacement.unwrap_or_default() } else { [0, 0] };
        m.centered = displacement.is_some();
        m.update_look(delta, now, elapsed, b.sensitivity * speed);
        m.last = Some(now);
    }
    // The mouse buttons held now, a bit per virtual key.
    // SAFETY: plain Win32 queries.
    let physical = [1u8, 2, 4, 5, 6]
        .into_iter()
        .filter(|vk| unsafe { GetAsyncKeyState((*vk).into()) } < 0)
        .fold(0u32, |v, vk| v | 1 << vk);
    // On the title's menus and map the mouse is theirs (`menumouse`): its
    // buttons and wheel are not the bindings'. Back in the world, a button
    // still held from a menu's click does nothing until let go.
    let ui = crate::mouselook::ui_mode();
    let was_ui = UI_WAS_ON.swap(ui != UiMode::None, Relaxed);
    if ui != UiMode::None && !was_ui {
        forget_buttons();
        *wheel() = Wheel::default();
    } else if ui == UiMode::None && was_ui {
        SWALLOWED.store(physical, Relaxed);
        forget_buttons();
    }
    let swallowed = SWALLOWED.fetch_and(physical, Relaxed) & physical;
    let ui_pad = super::menumouse::pad(ui, physical);
    static START: OnceLock<Instant> = OnceLock::new();
    let ms = now.duration_since(*START.get_or_init(|| now)).as_millis() as u64;
    let wheel_key = wheel().poll(ms);
    let held = |vk: u8| match vk {
        _ if ui != UiMode::None && (is_mouse_button(vk) || vk == WHEEL_UP || vk == WHEEL_DOWN) => false,
        WHEEL_UP | WHEEL_DOWN => wheel_key == Some(vk),
        _ if is_mouse_button(vk) => swallowed & (1 << vk) == 0 && (latched(vk) || physical & (1 << vk) != 0),
        _ => key_held(keys, vk),
    };
    let axes = b.axes.each_ref().map(|keys| u8::from(keys.iter().copied().any(held)) as f32);
    let moving = axes[2..6].iter().any(|a| *a != 0.0);
    let sprint_wanted = ui == UiMode::None && moving && b.sprint.iter().copied().any(held);
    let sprint_buttons = lock_sprint().step(sprint_wanted, now, b.sprint_mode);
    let mut buttons = b.buttons.iter().filter(|(vk, _)| held(*vk)).fold(ui_pad.buttons, |v, (_, bit)| v | bit)
        | sprint_buttons;
    buttons |= combos(b, now, held);
    let (mut left_trigger, mut right_trigger, mut left_y) = (axes[0], axes[1], axes[5] - axes[4]);
    // At the wheel the title drives with the triggers: the keys forward and
    // back are gas and brake, the RT keys (the left mouse button) shoot (RB)
    // but not on the weapon wheel, and the LT keys do nothing (there is no
    // aiming at the wheel).
    let driving = ui == UiMode::None && crate::mouselook::seat() == crate::mouselook::Seat::Driver;
    if driving {
        if axes[1] != 0.0 && !crate::mouselook::radial_wheel_active() {
            buttons |= RIGHT_SHOULDER;
        }
        (left_trigger, right_trigger, left_y) = (axes[4], axes[5], 0.0);
    }
    // Aiming (`AimSpeed`): the LT keys held on foot or as a passenger.
    AIMING.store(ui == UiMode::None && !driving && axes[0] != 0.0, Relaxed);
    Some(PadState {
        buttons,
        left_trigger: left_trigger.max(ui_pad.left_trigger),
        right_trigger: right_trigger.max(ui_pad.right_trigger),
        left_x: axes[3] - axes[2],
        left_y,
        // The look keys over the mouse while one is held.
        right_x: if axes[7] - axes[6] != 0.0 { axes[7] - axes[6] } else { m.stick[0] },
        right_y: if axes[9] - axes[8] != 0.0 { axes[9] - axes[8] } else { m.stick[1] },
    })
}


/// A combination's buttons follow each other this far apart, and the last
/// is held at least this long (the title sees each on a frame of its own).
/// The defaults of `ComboStep` and `ComboHold` (bindings.ini), in ms.
const COMBO_STEP_DEFAULT: u32 = 500;
const COMBO_HOLD_DEFAULT: u32 = 200;
static COMBO_STEP_MS: AtomicU32 = AtomicU32::new(COMBO_STEP_DEFAULT);
static COMBO_HOLD_MS: AtomicU32 = AtomicU32::new(COMBO_HOLD_DEFAULT);

/// The combinations' timing from now on (read again when bindings.ini changes).
fn set_combo_timing(b: &Bindings) {
    COMBO_STEP_MS.store(b.combo_step, Relaxed);
    COMBO_HOLD_MS.store(b.combo_hold, Relaxed);
}

/// When each combination's key went down (`Bindings::combos`), while it
/// plays.
static COMBOS: Mutex<Vec<Option<Instant>>> = Mutex::new(Vec::new());

/// The buttons the combinations press now: from its key's press, the first
/// button at once and each next one `ComboStep` later, all held while the
/// key is and at least until the last has been held `ComboHold`; a tap
/// plays it whole.
fn combos(b: &Bindings, now: Instant, held: impl Fn(u8) -> bool) -> u32 {
    let step = Duration::from_millis(COMBO_STEP_MS.load(Relaxed).into());
    let hold = Duration::from_millis(COMBO_HOLD_MS.load(Relaxed).into());
    let mut started = COMBOS.lock().unwrap_or_else(|e| e.into_inner());
    started.resize(b.combos.len(), None);
    let mut buttons = 0;
    for ((vk, bits), start) in b.combos.iter().zip(started.iter_mut()) {
        let down = held(*vk);
        let Some(at) = *start else {
            if down {
                *start = Some(now);
                buttons |= bits[0];
            }
            continue;
        };
        let elapsed = now.duration_since(at);
        let whole = step * (bits.len() as u32 - 1) + hold;
        if !down && elapsed >= whole {
            *start = None;
            continue;
        }
        for (i, bit) in bits.iter().enumerate() {
            if elapsed >= step * i as u32 {
                buttons |= bit;
            }
        }
    }
    buttons
}

/// Whether `vk` is held in `keys`. The poll reports Shift, Ctrl and Alt by
/// side only (`0xA0`..=`0xA5`, as devices do), so their generic keys
/// (`0x10`..=`0x12`, the names Shift, Ctrl and Alt) are either side's.
fn key_held(keys: &[KeyState], vk: u8) -> bool {
    let sides = match vk {
        0x10 => [0xA0, 0xA1],
        0x11 => [0xA2, 0xA3],
        0x12 => [0xA4, 0xA5],
        _ => [vk, vk],
    };
    keys.iter().any(|k| sides.contains(&k.virtual_key))
}

/// A sprint click starts this long after the player starts moving (the
/// stick already pushed when the game sees it in), and holds this long.
const SPRINT_DELAY: Duration = Duration::from_millis(60);
const SPRINT_CLICK: Duration = Duration::from_millis(120);
/// `tap`: A pressed this long, then let go this long, over and over.
const SPRINT_TAP_ON: Duration = Duration::from_millis(70);
const SPRINT_TAP_OFF: Duration = Duration::from_millis(90);

/// How the pad sprints (`SprintMode` in bindings.ini).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SprintMode {
    /// The left stick clicked once as the player starts moving.
    #[default]
    Click,
    /// The left stick held in while moving.
    HoldLs,
    /// A tapped over and over while moving (GTA V's way).
    TapA,
    /// A held while moving.
    HoldA,
}

impl SprintMode {
    fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "click" => Self::Click,
            "hold" | "holdls" => Self::HoldLs,
            "tap" | "tapa" => Self::TapA,
            "holda" => Self::HoldA,
            _ => return None,
        })
    }
}

/// Sprint as the pad does it, while the player moves with a sprint key held
/// (never standing still, where the stick's click is another action).
#[derive(Default)]
struct Sprint {
    /// Since when sprint has been wanted.
    since: Option<Instant>,
}

impl Sprint {
    /// The pad buttons sprint presses now.
    fn step(&mut self, wanted: bool, now: Instant, mode: SprintMode) -> u32 {
        if !wanted {
            self.since = None;
            return 0;
        }
        let since = *self.since.get_or_insert(now);
        let t = now.duration_since(since);
        match mode {
            SprintMode::Click => {
                if t >= SPRINT_DELAY && t < SPRINT_DELAY + SPRINT_CLICK {
                    LEFT_STICK
                } else {
                    0
                }
            }
            SprintMode::HoldLs => LEFT_STICK,
            SprintMode::HoldA => A,
            SprintMode::TapA => {
                let period = (SPRINT_TAP_ON + SPRINT_TAP_OFF).as_micros();
                if t.as_micros() % period < SPRINT_TAP_ON.as_micros() { A } else { 0 }
            }
        }
    }
}

fn lock_sprint() -> MutexGuard<'static, Sprint> {
    static SPRINT: OnceLock<Mutex<Sprint>> = OnceLock::new();
    SPRINT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// The mouse was the menus' at the last poll.
static UI_WAS_ON: AtomicBool = AtomicBool::new(false);
/// Mouse buttons held since a menu let the mouse go: ignored until let go.
static SWALLOWED: AtomicU32 = AtomicU32::new(0);

/// The windows' message handler (`larp_gpu::on_window_input`): mouse
/// buttons and the wheel noted, the buttons forgotten with the focus, and
/// the cursor hidden over the client area while the look holds it. Every
/// message but a hidden cursor's goes on to the window as before.
pub(crate) fn window_message(hwnd: *mut std::ffi::c_void, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    if !enabled() {
        return None;
    }
    crate::mouselook::window_message(hwnd, message, lparam);
    // The title's menus and map: the cursor shows and is theirs.
    let ui = crate::mouselook::ui_mode();
    if ui != UiMode::None {
        match message {
            wm::WM_SETCURSOR if (lparam & 0xFFFF) as u32 == wm::HTCLIENT => {
                // SAFETY: plain Win32 calls on the window's thread; a system cursor.
                unsafe { wm::SetCursor(wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW)) };
                return Some(1);
            }
            wm::WM_KILLFOCUS => forget_buttons(),
            _ => {
                super::menumouse::window_message(ui, hwnd, message, wparam, lparam);
            }
        }
        return None;
    }
    match message {
        wm::WM_MOUSEWHEEL => wheel_scroll(hwnd, i32::from((wparam >> 16) as u16 as i16)),
        wm::WM_KILLFOCUS => forget_buttons(),
        wm::WM_SETCURSOR if (lparam & 0xFFFF) as u32 == wm::HTCLIENT && hides_cursor() => {
            // SAFETY: a plain Win32 call on the window's thread.
            unsafe { wm::SetCursor(std::ptr::null_mut()) };
            return Some(1);
        }
        _ => {
            note_button(message, wparam);
        }
    }
    None
}

#[cfg(test)]
mod mouse_menu_tests {
    use super::*;

    #[test]
    fn mnk_write_setting_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("larp-mnk-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bindings.ini");
        std::fs::write(&path, "# c\r\n# InvertY = 0  # x\r\nLookSpeed = 1.0\r\nAimSpeed = 1.0\r\nRT = Mouse1\r\n").unwrap();
        write_setting(&path, "AimSpeed", "0.55").unwrap();
        write_setting(&path, "InvertY", "1").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "# c\r\n# InvertY = 0  # x\r\nLookSpeed = 1.0\r\nAimSpeed = 0.55\r\nInvertY = 1\r\nRT = Mouse1\r\n");
        let b = parse(&text).unwrap();
        assert_eq!((b.look_speed, b.aim_speed, b.aim.invert_y), (1.0, 0.55, true));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mnk_combo_dpad_then_x() {
        let b = parse("DpadDown+X = C\nB = LCtrl\nComboStep = 60\nComboHold = 120").unwrap();
        set_combo_timing(&b);
        assert_eq!(b.buttons, vec![(0xA2, BUTTONS.iter().find(|(n, _)| *n == "B").unwrap().1)]);
        let x = BUTTONS.iter().find(|(n, _)| *n == "X").unwrap().1;
        let t = Instant::now();
        let ms = |m: u64| t + Duration::from_millis(m);
        assert_eq!(combos(&b, ms(0), |_| true), DOWN);
        assert_eq!(combos(&b, ms(30), |_| false), DOWN);
        assert_eq!(combos(&b, ms(70), |_| false), DOWN | x);
        assert_eq!(combos(&b, ms(170), |_| false), DOWN | x);
        assert_eq!(combos(&b, ms(190), |_| false), 0);
        assert_eq!(combos(&b, ms(300), |_| false), 0);
    }

    #[test]
    fn mnk_speed_steps() {
        let s = MouseSetting::LookSpeed;
        assert_eq!(s.step(1.0, true), 1.05);
        assert_eq!(s.step(0.05, false), 0.05);
        assert_eq!(s.step(5.0, true), 5.0);
        assert_eq!(MouseSetting::InvertY.step(0.0, true), 1.0);
    }
}
