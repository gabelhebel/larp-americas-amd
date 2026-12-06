//! Who last wrote each slot of the host view heaps, and a dump of the heaps at a device
//! removal: for a crash whose fault comes from a view slot that holds no valid descriptor
//! (AMD's crash report, Radeon GPU Detective, gives the descriptor's bytes; the dump finds the
//! slot that holds them and this record says what wrote it and when).
//!
//! In every build: per slot two words, its last writer (a [`crate::shows::wrote`] label) with
//! the frame and a running count of writes, and the object the view shows (0: none). 16 bytes
//! a slot, 32 MB for a heap of 2^21 views; a write costs two relaxed stores. At a removal
//! ([`dump`]) each recorded heap's records (not its bytes: they lie in the removed card) go to
//! `logs\viewheap-<time>-<n>.bin` beside the project (`target\release\..\..\logs`), with the
//! labels in a `.txt`.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, RwLock};

use windows::Win32::Graphics::Direct3D12::{ID3D12DescriptorHeap, ID3D12Resource};
use windows::core::Interface;

/// The labels `crate::shows::wrote` is called with; a label not here is recorded as
/// `LABELS.len()` ("other").
const LABELS: &[&str] = &[
    "null",
    "as a buffer view",
    "as a root view's raw buffer view",
    "as an unordered buffer view",
    "as a constant view",
    "as a shader view of an object",
    "as an unordered view of an object",
    "as a view of a placed texture",
    "as a structure's view",
    "as a pass's view of a plane",
    "as NIS's view of its copy of the upscaled picture",
    "as NIS's view of the upscaled picture",
    "null: a refused buffer view",
];

/// A host view heap recorded: its CPU start, slot size, slots, and per slot the writer word
/// (label | frame << 8, low 40 bits; write count << 40) and the object. The heap is held so its
/// memory can be read at a dump.
struct Heap {
    heap: ID3D12DescriptorHeap,
    cpu: usize,
    step: usize,
    slots: usize,
    writer: Box<[AtomicU64]>,
    object: Box<[AtomicU64]>,
}

// SAFETY: D3D12 objects are free-threaded; the rest is atomics.
unsafe impl Send for Heap {}
// SAFETY: as above.
unsafe impl Sync for Heap {}

/// At most this many heaps are kept (the newest): a heap dropped from here is no longer held.
const KEPT: usize = 4;

static HEAPS: RwLock<Vec<Heap>> = RwLock::new(Vec::new());
static WRITES: AtomicU64 = AtomicU64::new(0);

/// A shader-visible view heap of `slots` slots of `step` bytes from `cpu` was made.
pub(crate) fn heap(heap: &ID3D12DescriptorHeap, cpu: usize, step: u32, slots: u32) {
    let n = slots as usize;
    let mut heaps = HEAPS.write().unwrap_or_else(|e| e.into_inner());
    heaps.retain(|h| h.cpu != cpu);
    if heaps.len() >= KEPT {
        heaps.remove(0);
    }
    heaps.push(Heap {
        heap: heap.clone(),
        cpu,
        step: step as usize,
        slots: n,
        writer: (0..n).map(|_| AtomicU64::new(0)).collect(),
        object: (0..n).map(|_| AtomicU64::new(0)).collect(),
    });
}

/// The slot at CPU address `at` was written by `by`, a view of `object`.
#[inline]
pub(crate) fn wrote(at: usize, object: Option<&ID3D12Resource>, by: &'static str) {
    let heaps = HEAPS.read().unwrap_or_else(|e| e.into_inner());
    for h in heaps.iter() {
        let Some(off) = at.checked_sub(h.cpu) else { continue };
        let index = off / h.step.max(1);
        if index >= h.slots {
            continue;
        }
        let label = LABELS.iter().position(|l| *l == by).unwrap_or(LABELS.len()) as u64;
        let frame = crate::frame::current() & 0xffff_ffff;
        let count = WRITES.fetch_add(1, Relaxed) & 0xff_ffff;
        h.writer[index].store(label | frame << 8 | count << 40, Relaxed);
        h.object[index].store(object.map_or(0, |o| o.as_raw() as u64), Relaxed);
        return;
    }
}

/// The folder the dumps go to: `logs` beside the project (from `target\<profile>\larp.exe`),
/// else `logs` in the working folder.
fn folder() -> std::path::PathBuf {
    let project = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).map(|p| p.to_path_buf()));
    let base = project.filter(|p| p.join("Cargo.toml").exists()).unwrap_or_else(|| std::path::PathBuf::from("."));
    base.join("logs")
}

/// At a device removal: every recorded heap's bytes and slot records to a file (once).
/// Returns a note for the removal report.
pub(crate) fn dump() -> String {
    static DONE: Mutex<bool> = Mutex::new(false);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if *done {
        return String::new();
    }
    *done = true;
    let heaps = HEAPS.read().unwrap_or_else(|e| e.into_inner());
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut said = Vec::new();
    for (n, h) in heaps.iter().enumerate() {
        let path = dir.join(format!("viewheap-{stamp}-{n}.bin"));
        let mut bytes: Vec<u8> = Vec::with_capacity(32 + h.slots * (h.step + 16));
        bytes.extend_from_slice(b"LARPVH1\0");
        bytes.extend_from_slice(&(h.cpu as u64).to_le_bytes());
        // SAFETY: a live heap (held).
        let gpu = unsafe { h.heap.GetGPUDescriptorHandleForHeapStart().ptr };
        bytes.extend_from_slice(&gpu.to_le_bytes());
        bytes.extend_from_slice(&(h.step as u32).to_le_bytes());
        bytes.extend_from_slice(&(h.slots as u32).to_le_bytes());
        // The heap's bytes are not read: they lie in the card's memory, read over PCIe from a
        // device that was just removed (2026-12-06: the PC went off right after such a read; not
        // shown to be the cause, not risked again). Only the records, in our own memory.
        for i in 0..h.slots {
            bytes.extend_from_slice(&h.writer[i].load(Relaxed).to_le_bytes());
            bytes.extend_from_slice(&h.object[i].load(Relaxed).to_le_bytes());
        }
        match std::fs::write(&path, &bytes) {
            Ok(()) => said.push(path.display().to_string()),
            Err(e) => said.push(format!("{} not written: {e}", path.display())),
        }
    }
    let labels: String = LABELS.iter().enumerate().map(|(i, l)| format!("{i}\t{l}\n")).collect();
    let _ = std::fs::write(dir.join(format!("viewheap-{stamp}-labels.txt")), labels);
    tracing::error!(files = ?said, frame = crate::frame::current(), "view heaps dumped at the removal");
    format!("; view heaps dumped: {said:?}")
}
