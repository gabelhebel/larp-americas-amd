//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `larp_gpu::overlay`.

use std::time::{Duration, Instant};

use larp_game::settings::{Page, When};
use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use super::{Pick, QUEUED, State, file, save, state};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

const COLUMNS: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 2;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; 3],
    top: [usize; 3],
    /// On the mouse page, while a value is being chosen: the value it had
    /// and the one chosen.
    mouse_edit: Option<(f32, f32)>,
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default).
    edit: Option<usize>,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line for the next panel (a refused change).
    note: Option<String>,
}

const PAGES: [Page; 2] = [Page::Picture, Page::Untested];
/// The pages' names: the title's options' pages, then mouse and keys.
const PAGE_NAMES: [&str; 3] = ["Picture", "Untested", "Mouse & keys"];
const MOUSE_PAGE: usize = 2;

/// The options of page `page`, by index into the state's.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    let Some(&page) = PAGES.get(page) else { return Vec::new() };
    (0..s.opts.len())
        .filter(|&i| s.opts[i].def.page == page)
        .collect()
}

/// Where `pick` stands in an option's picks: the default first.
fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// The menu's share of a poll of the input: `held`, the actions held now,
/// and whether anything at all is pressed. True if the title is to get no
/// input from this poll.
pub fn input(held: u32, anything: bool) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    }
    true
}

fn close(s: &mut State) {
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.mouse_edit = None;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = true;
    overlay::hide();
}

fn act_on(s: &mut State, act: u32) {
    if s.menu.page == MOUSE_PAGE {
        return act_on_mouse(s, act);
    }
    let page = s.menu.page;
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let n = s.opts[o].def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            change(s, o, pick(e));
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_NAMES.len() - 1) % PAGE_NAMES.len();
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_NAMES.len();
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(format!(
                    "Fixed by {var} in the environment: not changed here."
                ))
            }
            None => s.menu.edit = Some(index(s.opts[o].wanted)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    // The cursor's row stays in view.
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The mouse page: Up/Down move, A changes, Left/Right choose the value,
/// A again sets it (at once, and into bindings.ini), B cancels.
fn act_on_mouse(s: &mut State, act: u32) {
    use crate::modules::gameinput::{MOUSE_SETTINGS, mouse_value, save_mouse_value};
    let page = s.menu.page;
    let n = MOUSE_SETTINGS.len();
    let at = s.menu.cursor[page].min(n - 1);
    let setting = MOUSE_SETTINGS[at];
    s.menu.note = None;
    if let Some((was, now)) = s.menu.mouse_edit {
        if act & (LEFT | DOWN) != 0 {
            s.menu.mouse_edit = Some((was, setting.step(now, false)));
        } else if act & (RIGHT | UP) != 0 {
            s.menu.mouse_edit = Some((was, setting.step(now, true)));
        } else if act & CONFIRM != 0 {
            s.menu.mouse_edit = None;
            s.menu.note = Some(match save_mouse_value(setting, now) {
                Ok(path) => format!("{} = {}, at once; written to {}", setting.key(), setting.text(now), path.display()),
                Err(e) => format!("{} = {} for this run; not written ({e})", setting.key(), setting.text(now)),
            });
        } else if act & BACK != 0 {
            s.menu.mouse_edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + n - 1) % n;
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % n;
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_NAMES.len() - 1) % PAGE_NAMES.len();
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_NAMES.len();
    } else if act & CONFIRM != 0 {
        match mouse_value(setting) {
            Some(v) => s.menu.mouse_edit = Some((v, v)),
            None => s.menu.note = Some("Mouse and keyboard is off: no bindings.ini beside Start.cmd.".to_owned()),
        }
    } else if act & BACK != 0 {
        close(s);
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    opt.wanted = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    s.file.set(def.key, text, def.page);
    let saved = match save(&s.path, &s.file.text()) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

/// Words of `text` in lines of at most `width` characters.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("now", Tone::Now),
        When::Reset => ("now, resets", Tone::Now),
        When::Start(_) => ("next start", Tone::Later),
    }
}

/// The title row: "Settings" and the pages, `page` the one shown.
fn title_row(page: usize) -> Row {
    let mut title = vec![span(1, "Settings", Tone::Heading)];
    let mut column = 32;
    for (i, name) in PAGE_NAMES.iter().enumerate() {
        let tone = if i == page { Tone::Value } else { Tone::Dim };
        let text = if i == page { format!("[{name}]") } else { format!(" {name} ") };
        let width = text.len() as u16 + 2;
        title.push(span(column, text, tone));
        column += width;
    }
    row(Band::Title, title)
}

/// The name of a bindings.ini button, with what it does in the game where
/// that is known.
fn binding_name(out: &str) -> String {
    let what = match out.to_ascii_lowercase().as_str() {
        "moveup" => "Forward / gas",
        "movedown" => "Back / brake",
        "moveleft" => "Left",
        "moveright" => "Right",
        "rt" => "Shoot (RT)",
        "lt" => "Aim (LT)",
        "a" => "Jump / handbrake (A)",
        "b" => "Crouch (B)",
        "x" => "Reload (X)",
        "ls" => "Sprint (LS)",
        "dpaddown+x" => "Camera (D-down+X)",
        _ => return out.to_owned(),
    };
    what.to_owned()
}

/// The mouse page: the mouse settings (changed here, at once) and the keys
/// as bindings.ini binds them (changed there, at the next start). As tall
/// as the other pages.
fn show_mouse(s: &State) {
    use crate::modules::gameinput::{MOUSE_SETTINGS, binding_lines, mouse_value};
    let page = s.menu.page;
    let at = s.menu.cursor[page].min(MOUSE_SETTINGS.len() - 1);
    let mut rows = vec![title_row(page)];
    rows.push(row(
        Band::Plain,
        vec![
            span(1, "Mouse and keyboard (bindings.ini).", Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, MOUSE_SETTINGS.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for (i, setting) in MOUSE_SETTINGS.iter().enumerate() {
        let selected = i == at;
        let mut spans = vec![span(LABEL_AT, setting.label(), if selected { Tone::Heading } else { Tone::Text })];
        match (mouse_value(*setting), s.menu.mouse_edit.filter(|_| selected)) {
            (None, _) => spans.push(span(VALUE_AT, "off", Tone::Fixed)),
            (Some(_), Some((_, v))) => spans.push(span(VALUE_AT, format!("< {} >", setting.text(v)), Tone::Value)),
            (Some(v), None) => spans.push(span(VALUE_AT, setting.text(v), Tone::Value)),
        }
        spans.push(span(WHEN_AT, "now", Tone::Now));
        rows.push(row(if selected { Band::Selected } else { Band::Plain }, spans));
    }
    // The keys in two columns, below the settings and a heading (the page
    // grows when they need more rows).
    let keys = binding_lines();
    let room = (VISIBLE - MOUSE_SETTINGS.len() - 1).max(keys.len().div_ceil(2));
    rows.push(row(
        Band::Plain,
        vec![span(1, "Keys (change them in bindings.ini; they apply at the next start)", Tone::Dim)],
    ));
    let half = COLUMNS / 2;
    let fits = room * 2;
    for r in 0..room {
        let mut spans = Vec::new();
        for c in 0..2 {
            let i = c * room + r;
            let Some((out, bound)) = keys.get(i) else { continue };
            let column = c as u16 * half;
            if i + 1 == fits && keys.len() > fits {
                spans.push(span(
                    column + LABEL_AT,
                    format!("... {} more in bindings.ini", keys.len() + 1 - fits),
                    Tone::Dim,
                ));
                continue;
            }
            spans.push(span(column + LABEL_AT, binding_name(out), Tone::Text));
            spans.push(span(column + 23, bound.clone(), Tone::Value));
        }
        rows.push(row(Band::Plain, spans));
    }
    rows.push(rule());
    let setting = MOUSE_SETTINGS[at];
    let mut about = wrap(setting.about(), (COLUMNS - 2) as usize);
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let mut effect = wrap("Takes effect at once and is written to bindings.ini.", (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Now)]));
    }
    rows.push(row(Band::Plain, vec![span(1, s.menu.note.clone().unwrap_or_default(), Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.mouse_edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &State) {
    if s.menu.page == MOUSE_PAGE {
        return show_mouse(s);
    }
    let page = s.menu.page;
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let mut rows = Vec::new();
    rows.push(title_row(page));
    let about_page = match PAGES[page] {
        Page::Picture => "Read in the title's code.",
        Page::Untested => "Read by the title; their effect on this host is not known.",
    };
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about_page, Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = top + slot == at;
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, opt.def.label, label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, "environment", Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", opt.text(pick(e))),
                    Tone::Value,
                ));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, opt.text(opt.wanted), Tone::Value));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    rows.push(rule());
    let selected = list.get(at).map(|&o| &s.opts[o]);
    let mut about = selected.map_or_else(Vec::new, |o| wrap(o.def.about, (COLUMNS - 2) as usize));
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                format!("Fixed by {var}={text} in the environment; the file's value is not used."),
                Tone::Fixed,
                String::new(),
            ),
            _ => {
                let when = o.when(s.live);
                let tone = if matches!(when, When::Now | When::Reset) {
                    Tone::Now
                } else {
                    Tone::Later
                };
                let running = if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                    format!("This run: {}.", o.text(o.running))
                } else {
                    super::ours_status(o.def.target)
                };
                (file::when(when), tone, running)
            }
        },
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = wrap(&effect, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.manager.is_none() && selected.is_some_and(|o| o.def.target.in_block()) {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                "No hooks for this build: the title's settings are not changed.",
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if s.menu.edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}
