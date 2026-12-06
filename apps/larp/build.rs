//! Exports the two data symbols the D3D12 loader reads to pick the Agility
//! SDK's runtime (`src/agility.rs`), and compiles the replacement shaders.
//!
//! The replacement shaders (`shaders/replace/`, its `README.md`) are loaded
//! by the layer from `target/shader-replace/`, compiled. They are compiled
//! here so that no build of the program leaves them out or behind their
//! sources: each `<16 hex>.<stage>.hlsl` into `<16 hex>.<stage>.dxil` when
//! that is missing or older than the source or than any include (`*.hlsli`,
//! `*.h` under `shaders/`); and a `.views` or `.interface` file beside a
//! source is copied beside the output. A file that fails, or is misnamed,
//! fails the build.
//!
//! The compiler is dxc: the one `DXC` names, else on a Windows host the
//! newest of the Windows Kits, else `dxc` on the path. Flags: `-O3` (dxc's
//! default, stated); validation on, which also writes the container's hash
//! (native D3D12 refuses a container without one outside developer mode);
//! `-Qstrip_reflect` drops the reflection part, which no runtime reads.
//!
//! The script runs again when anything under `shaders/` changes, and when
//! the output folder does: a compiled file taken out of it (to see a fault
//! go with a replacement) is put back by the next build. A build that
//! wrote into that folder is therefore followed by one more run of the
//! script, which writes nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
    }
    replacements();
}

/// A replacement's stage names and dxc's target profiles.
const STAGES: [(&str, &str); 4] = [("compute", "cs_6_6"), ("pixel", "ps_6_6"), ("vertex", "vs_6_6"), ("mesh", "ms_6_6")];

/// The target profile of a file named `<16 hex>.<stage>` (without its
/// extension); `None` for any other name.
fn profile(name: &str) -> Option<&'static str> {
    let (hash, stage) = name.split_once('.')?;
    if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    STAGES.iter().find(|(s, _)| *s == stage).map(|(_, p)| *p)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The newest include under `dir`, by modification time.
fn newest_include(dir: &Path, newest: &mut Option<SystemTime>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            newest_include(&path, newest);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("hlsli" | "h")) {
            *newest = (*newest).max(modified(&path));
        }
    }
}

fn dxc() -> PathBuf {
    if let Some(named) = std::env::var_os("DXC").filter(|d| !d.is_empty()) {
        return named.into();
    }
    #[cfg(windows)]
    {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("dxc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return newest;
        }
    }
    "dxc".into()
}

/// One file compiled; written beside the output and renamed, so a reader
/// never sees half a file, and on failure the old output stays.
fn compile(dxc: &Path, from: &Path, to: &Path, profile: &str) -> Result<(), String> {
    let part = to.with_extension("dxil.part");
    let run = Command::new(dxc)
        .args(["-nologo", "-T", profile, "-E", "main", "-HV", "2021", "-O3", "-Qstrip_reflect"])
        .arg(from)
        .arg("-Fo")
        .arg(&part)
        .output()
        .map_err(|e| format!("dxc ({}) did not start: {e}; name the compiler in DXC", dxc.display()))?;
    if !run.status.success() {
        return Err(format!("{}:\n{}", from.display(), String::from_utf8_lossy(&run.stderr)));
    }
    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))
}

fn replacements() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let shaders = repo.join("shaders");
    let sources = shaders.join("replace");
    let out = repo.join("target").join("shader-replace");
    println!("cargo:rerun-if-changed={}", shaders.display());
    println!("cargo:rerun-if-changed={}", out.display());
    println!("cargo:rerun-if-env-changed=DXC");
    let Ok(entries) = std::fs::read_dir(&sources) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.sort();
    std::fs::create_dir_all(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    let mut include = None;
    newest_include(&shaders, &mut include);
    let mut compiler: Option<PathBuf> = None;
    let mut failed: Vec<String> = Vec::new();
    for path in &files {
        let (Some(name), Some(kind)) =
            (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|e| e.to_str()))
        else {
            continue;
        };
        if !matches!(kind, "hlsl" | "views" | "interface") {
            continue;
        }
        let Some(profile) = profile(name) else {
            failed.push(format!("{}: not named <16 hex digits>.<compute|pixel|vertex|mesh>.{kind}", path.display()));
            continue;
        };
        let from = modified(path);
        if kind != "hlsl" {
            let to = out.join(format!("{name}.{kind}"));
            if modified(&to) < from
                && let Err(e) = std::fs::copy(path, &to)
            {
                failed.push(format!("{}: {e}", to.display()));
            }
            continue;
        }
        let to = out.join(format!("{name}.dxil"));
        if modified(&to).is_some_and(|made| Some(made) >= from && Some(made) >= include) {
            continue;
        }
        if let Err(e) = compile(compiler.get_or_insert_with(dxc), path, &to, profile) {
            failed.push(e);
        }
    }
    for &size in SIZED_HEAPS {
        sized(&sources, &shaders, &out, size, include, &mut compiler, &mut failed);
    }
    assert!(failed.is_empty(), "replacement shaders:\n{}", failed.join("\n"));
}

/// The host view-heap sizes other than the portable one (1,000,000 views) the replacements are
/// also compiled for: the layer's uncapped heap (`larp_gpu::descriptor::host`'s
/// `UNCAPPED_VIEWS`, 2^21, the size on AMD).
///
/// The sources are written for a heap of 1,000,000 views, as the translator lays it out there:
/// null slot 999999 (every view index is clamped to it), the null slot that ends the title's
/// slots 606782, the raw view of the title's graphics heap 606783 (`larp_shader::emit`'s
/// `view_heap_limit`, `view_title_limit`, `heap_view_slot`). On a larger heap those are other
/// slots: compiled as written, a replacement reads the title's constants through whatever view
/// is at 606783 and a view it means to be null through a title view (on an RX 9070 XT the
/// world was lit by the sky alone: the shadow cascades and the ray-traced lights read
/// garbage). So each is compiled again per size, those three numbers replaced by that size's,
/// into `shader-replace/views-<size>/`, which the layer reads on a host with that heap.
const SIZED_HEAPS: &[u32] = &[1 << 21];

/// The view heap's own slots past the title's (`larp_gpu::descriptor::host`'s `SINGLES` and
/// `STAGED`), with its two null slots: the title's slots end at `size - 2 - SINGLES - STAGED`.
const HOST_SLOTS: u32 = (1 << 17) + (1 << 18);

/// `text` with every whole number `from` (with or without HLSL's `u`) replaced by `to`: not a
/// part of a longer number, a name or a float.
fn renumber(text: &str, from: &str, to: &str) -> String {
    let bytes = text.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'.';
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = text[at..].find(from) {
        let start = at + found;
        let mut end = start + from.len();
        let before = start.checked_sub(1).map(|i| bytes[i]);
        let mut after = bytes.get(end).copied();
        if after == Some(b'u') {
            after = bytes.get(end + 1).copied();
            end += 1;
        }
        out.push_str(&text[at..start]);
        if before.is_some_and(word) || after.is_some_and(word) {
            out.push_str(&text[start..end]);
        } else {
            out.push_str(to);
            out.push_str(&text[start + from.len()..end]);
        }
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// The replacements compiled for a view heap of `size` slots ([`SIZED_HEAPS`]) into
/// `<out>/views-<size>/`: each source and include written with the portable heap's three slot
/// numbers replaced by the size's into the build's own folder, compiled from there.
fn sized(
    sources: &Path,
    shaders: &Path,
    out: &Path,
    size: u32,
    include: Option<SystemTime>,
    compiler: &mut Option<PathBuf>,
    failed: &mut Vec<String>,
) {
    const PORTABLE: u32 = 1_000_000;
    let layout = |size: u32| [size - 1, size - 2 - HOST_SLOTS, size - 1 - HOST_SLOTS];
    let numbers: Vec<(String, String)> = layout(PORTABLE)
        .iter()
        .zip(layout(size))
        .map(|(from, to)| (from.to_string(), to.to_string()))
        .collect();
    let renumbered = |text: &str| numbers.iter().fold(text.to_owned(), |t, (from, to)| renumber(&t, from, to));
    let dest = out.join(format!("views-{size}"));
    let work = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join(format!("views-{size}"));
    for dir in [&dest, &work] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            failed.push(format!("{}: {e}", dir.display()));
            return;
        }
    }
    // The includes, renumbered beside the sources that include them.
    let mut includes = Vec::new();
    collect_includes(shaders, &mut includes);
    for path in &includes {
        let Some(name) = path.file_name() else { continue };
        match std::fs::read_to_string(path) {
            Ok(text) => {
                if let Err(e) = std::fs::write(work.join(name), renumbered(&text)) {
                    failed.push(format!("{}: {e}", work.join(name).display()));
                }
            }
            Err(e) => failed.push(format!("{}: {e}", path.display())),
        }
    }
    let Ok(entries) = std::fs::read_dir(sources) else { return };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.sort();
    for path in &files {
        let (Some(name), Some(kind)) =
            (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|e| e.to_str()))
        else {
            continue;
        };
        let Some(profile) = profile(name) else { continue };
        let from = modified(path);
        match kind {
            "views" | "interface" => {
                let to = dest.join(format!("{name}.{kind}"));
                if modified(&to) < from
                    && let Err(e) = std::fs::copy(path, &to)
                {
                    failed.push(format!("{}: {e}", to.display()));
                }
            }
            "hlsl" => {
                let to = dest.join(format!("{name}.dxil"));
                if modified(&to).is_some_and(|made| Some(made) >= from && Some(made) >= include) {
                    continue;
                }
                let text = match std::fs::read_to_string(path) {
                    Ok(text) => text,
                    Err(e) => {
                        failed.push(format!("{}: {e}", path.display()));
                        continue;
                    }
                };
                let source = work.join(format!("{name}.hlsl"));
                if let Err(e) = std::fs::write(&source, renumbered(&text)) {
                    failed.push(format!("{}: {e}", source.display()));
                    continue;
                }
                if let Err(e) = compile(compiler.get_or_insert_with(dxc), &source, &to, profile) {
                    failed.push(e);
                }
            }
            _ => {}
        }
    }
}

/// The includes (`*.hlsli`, `*.h`) under `dir`.
fn collect_includes(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_includes(&path, found);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("hlsli" | "h")) {
            found.push(path);
        }
    }
}
