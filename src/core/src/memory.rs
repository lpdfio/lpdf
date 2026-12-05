//! The memory cap of a render.
//!
//! The wasm builds count every allocation with `Counting`, their global allocator. A render starts its cap with
//! `start`, and the parse, the data binding, the layout and the PDF write ask `check` as they go: once the bytes the
//! render holds have gone past the cap, at any moment since it started, the render stops with the cap's error, an
//! ordinary engine error that reads the same in every SDK. What the render holds is counted, not the size of the
//! WebAssembly memory, which never shrinks and stays at its high point after a big render.
//!
//! An allocation is never refused: refused, it would end the engine with a trap. The count only marks the render as
//! past its cap, and the next check stops it. One allocation past the cap and past what WebAssembly can address
//! between two checks still traps, which each SDK reports as the engine crashing.
//!
//! The counts are kept for each thread. The wasm builds have one, and the native tests run on many at once, each
//! render on its own. A native build without `Counting`, such as the command line or the benchmarks, counts nothing,
//! so its renders never reach the cap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// The cap of a render when the engine's options leave it out, in megabytes.
pub(crate) const DEFAULT_CAP_MB: u32 = 1024;

/// The highest cap, in megabytes: 32-bit WebAssembly addresses 4 GB at most, so a render can't hold more.
pub(crate) const MAX_CAP_MB: u32 = 4096;

const BYTES_PER_MB: i64 = 1_048_576;

thread_local! {
    /// The bytes allocated and not yet freed on this thread.
    static LIVE: Cell<i64> = const { Cell::new(0) };
    /// The most `LIVE` has been since the last `mark`.
    static PEAK: Cell<i64> = const { Cell::new(0) };
    /// The `LIVE` past which the render is past its cap; `i64::MAX` outside a render.
    static LIMIT: Cell<i64> = const { Cell::new(i64::MAX) };
    /// Whether `LIVE` went past `LIMIT` since the render started.
    static PASSED: Cell<bool> = const { Cell::new(false) };
    /// The cap of the render going on, in megabytes, for its error.
    static CAP_MB: Cell<u32> = const { Cell::new(DEFAULT_CAP_MB) };
    /// What goes on under the cap, for its error.
    static WORK: Cell<Work> = const { Cell::new(Work::Render) };
}

/// What a memory cap or a deadline (`deadline.rs`) is for, so that the error of each names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    Render,
    Merge,
    Split,
    Stamp,
    /// The reading of an invoice's values, `extractInvoiceData`.
    Reading,
}

impl Work {
    /// The work's name in its errors, and how to do it in smaller parts, which the errors of its cap and of its timeout
    /// give beside a larger limit: `None` for the reading of an invoice, which has no parts.
    pub(crate) fn name_and_parts(self) -> Option<(&'static str, &'static str)> {
        match self {
            Work::Render => Some(("render", "render the document in smaller parts")),
            Work::Merge => Some(("merge", "merge the files in smaller groups")),
            Work::Split => Some(("split", "split fewer pages at a time")),
            Work::Stamp => Some(("stamp", "stamp the pages in smaller groups")),
            Work::Reading => None,
        }
    }
}

/// The system's allocator, counting the bytes it holds for this thread.
// A native build of the core, such as the command line's, keeps its own allocator and leaves this unused.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
pub(crate) struct Counting;

// SAFETY: every call goes to the system allocator with the caller's arguments; the counting around it touches only
// thread-local cells of plain numbers, which need no allocation and no destructor.
//
// In the JS build each method stays a function of its own. The system allocator there is dlmalloc, written in Rust,
// which reads a block's size from the bytes before the block. Inlined into a function that also allocates the block
// through `__rust_alloc`, that read lies outside the only block the optimizer knows of, which it may then take as
// uninitialized: rustc 1.100 turned the check of a free's size into a certain panic that way, and the engine trapped on
// every AES-256 render. Out of line, the allocator's code never shares a function with the allocation. The WASI build
// and the native ones allocate through C, which the optimizer can't see into.
unsafe impl GlobalAlloc for Counting {
    #[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), inline(never))]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pages = pages();
        // SAFETY: the caller keeps the contract of `GlobalAlloc::alloc`, which is the system's.
        let ptr = unsafe { System.alloc(layout) };
        reserve_past(pages);
        if !ptr.is_null() {
            grow(layout.size() as i64);
        }
        ptr
    }

    #[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), inline(never))]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pages = pages();
        // SAFETY: as for `alloc`.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        reserve_past(pages);
        if !ptr.is_null() {
            grow(layout.size() as i64);
        }
        ptr
    }

    #[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), inline(never))]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by this allocator, so by the system's, with `layout`.
        unsafe { System.dealloc(ptr, layout) };
        grow(-(layout.size() as i64));
    }

    #[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), inline(never))]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let pages = pages();
        // SAFETY: as for `dealloc`, and the caller keeps the contract of `GlobalAlloc::realloc`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        reserve_past(pages);
        if !new_ptr.is_null() {
            grow(new_size as i64 - layout.size() as i64);
        }
        new_ptr
    }
}

/// The pages of the WebAssembly memory, in the JS build: 0 in the others, which never reserve.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn pages() -> usize {
    core::arch::wasm32::memory_size(0)
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
fn pages() -> usize {
    0
}

/// The bytes the JS build grows its memory by at the least.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
const RESERVE: usize = 32 * 1_048_576;

/// After an allocation that grew the memory from `pages`, in the JS build, grow it by `RESERVE` more and hand that
/// to the system's allocator as free room. Each time the memory grows, V8 collects the JavaScript heap whole, and the
/// system's allocator grows it only by what an allocation lacks: a render that grows to 400 MB in steps that small
/// spends most of its time in the collector.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
fn reserve_past(pages: usize) {
    if self::pages() != pages {
        // Never fails the allocation it follows: past what WebAssembly addresses, the block is null and left.
        if let Ok(layout) = Layout::from_size_align(RESERVE, 16) {
            // SAFETY: a block of the system's, given back to it at once with its own layout.
            unsafe {
                let block = System.alloc(layout);
                if !block.is_null() {
                    System.dealloc(block, layout);
                }
            }
        }
    }
}

#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
fn grow(bytes: i64) {
    let live = LIVE.get() + bytes;
    LIVE.set(live);
    if live > PEAK.get() {
        PEAK.set(live);
    }
    if live > LIMIT.get() {
        PASSED.set(true);
    }
}

/// The cap of a render, from the `max_memory_mb` an engine was given: `DEFAULT_CAP_MB` when it gave none.
///
/// Returns an error naming the range when `mb` is not a whole number from 1 to `MAX_CAP_MB`.
pub(crate) fn cap_mb(mb: Option<f64>) -> Result<u32, String> {
    match mb {
        None => Ok(DEFAULT_CAP_MB),
        Some(mb) if mb.fract() == 0.0 && (1.0..=f64::from(MAX_CAP_MB)).contains(&mb) => Ok(mb as u32),
        Some(mb) => Err(cap_error(&mb.to_string())),
    }
}

/// The error of a memory cap given as `shown`, which is not a whole number of megabytes from 1 to `MAX_CAP_MB`.
pub(crate) fn cap_error(shown: &str) -> String {
    format!(
        "the memory cap is a whole number of megabytes from 1 to {MAX_CAP_MB}, not {shown}: WebAssembly addresses \
        {MAX_CAP_MB} MB at most"
    )
}

/// The cap of the render going on, until it is dropped.
#[must_use = "the cap holds only while the guard lives"]
pub(crate) struct Cap(());

/// Start the cap of a render: from here, the render may hold `cap_mb` megabytes more than this thread holds now.
#[allow(dead_code, reason = "the WASI binary and the native library start their caps with `start_from`")]
pub(crate) fn start(cap_mb: u32) -> Cap {
    start_from(cap_mb, mark())
}

/// Start the cap of a render that began at `mark`, before its cap was known: what it held since, freed or not, counts
/// too.
pub(crate) fn start_from(cap_mb: u32, mark: i64) -> Cap {
    start_work_from(cap_mb, mark, Work::Render)
}

/// Start the cap of `work`, `start` whose error names a merge, a split, a stamp or the reading of an invoice instead
/// of a render.
#[allow(dead_code, reason = "the WASI binary starts its caps with `start_work_from`")]
pub(crate) fn start_work(cap_mb: u32, work: Work) -> Cap {
    start_work_from(cap_mb, mark(), work)
}

/// Start the cap of `work` that began at `mark`, `start_from` whose error names the work.
pub(crate) fn start_work_from(cap_mb: u32, mark: i64, work: Work) -> Cap {
    CAP_MB.set(cap_mb);
    WORK.set(work);
    LIMIT.set(mark + i64::from(cap_mb) * BYTES_PER_MB);
    PASSED.set(PEAK.get() > LIMIT.get());
    Cap(())
}

/// Mark the start of a render whose cap starts later, with `start_from`: the bytes this thread holds now, from which
/// the most it holds is followed.
pub(crate) fn mark() -> i64 {
    let live = LIVE.get();
    PEAK.set(live);
    live
}

impl Drop for Cap {
    fn drop(&mut self) {
        LIMIT.set(i64::MAX);
        PASSED.set(false);
        WORK.set(Work::Render);
    }
}

/// Whether the render going on has held more than its cap.
pub(crate) fn passed() -> bool {
    PASSED.get()
}

/// The cap's error once the render going on has held more than its cap.
pub(crate) fn check() -> Result<(), String> {
    if !passed() {
        return Ok(());
    }
    Err(past_cap())
}

/// The cap's error when the render going on would pass its cap by holding `bytes` more, asked before an allocation
/// whose size a file gives, such as the pixels of an image the file says are there. Past what WebAssembly can address,
/// that allocation would trap before the next `check` could stop the render.
pub(crate) fn reserve(bytes: u64) -> Result<(), String> {
    let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
    if LIVE.get().saturating_add(bytes) > LIMIT.get() {
        return Err(past_cap());
    }
    Ok(())
}

fn past_cap() -> String {
    let cap = CAP_MB.get();
    let Some((what, parts)) = WORK.get().name_and_parts() else {
        return format!(
            "the reading of the invoice needs more memory than its cap of {cap} MB: a larger cap in the engine's \
            options reads it, where the call takes them"
        );
    };
    format!("the {what} needs more memory than its cap of {cap} MB: raise the cap in the engine's options, or {parts}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_render_that_holds_more_than_its_cap_is_stopped_at_the_next_check() {
        let _cap = start(1);
        assert_eq!(check(), Ok(()));
        let held = vec![0u8; 2 * BYTES_PER_MB as usize];
        let error = check().unwrap_err();
        assert!(error.contains("its cap of 1 MB"), "{error}");
        drop(held);
        assert!(check().is_err(), "the render went past its cap once, which is enough");
    }

    #[test]
    fn a_reservation_past_the_cap_is_refused_before_anything_is_allocated() {
        let _cap = start(1);
        assert_eq!(reserve(1000), Ok(()));
        let error = reserve(2 * BYTES_PER_MB as u64).unwrap_err();
        assert!(error.contains("its cap of 1 MB"), "{error}");
        assert!(!passed(), "nothing was allocated, so the render is still under its cap");
        assert!(reserve(u64::MAX).is_err());
    }

    #[test]
    fn a_reservation_outside_a_render_is_never_refused() {
        assert_eq!(reserve(u64::MAX / 2), Ok(()));
    }

    #[test]
    fn what_the_thread_held_before_the_render_does_not_count() {
        let before = vec![0u8; 3 * BYTES_PER_MB as usize];
        let _cap = start(1);
        let small = vec![0u8; 1000];
        assert_eq!(check(), Ok(()));
        drop((before, small));
    }

    #[test]
    fn a_render_started_earlier_counts_what_it_held_before_its_cap_started() {
        let before = mark();
        drop(vec![0u8; 2 * BYTES_PER_MB as usize]);
        let _cap = start_from(1, before);
        assert!(check().is_err(), "what it held, though it was freed, counts");
    }

    #[test]
    fn the_cap_ends_with_its_guard() {
        {
            let _cap = start(1);
            let held = vec![0u8; 2 * BYTES_PER_MB as usize];
            assert!(passed());
            drop(held);
        }
        assert!(!passed());
        let _held = vec![0u8; 2 * BYTES_PER_MB as usize];
        assert_eq!(check(), Ok(()));
    }

    #[test]
    fn the_cap_of_a_reading_names_the_reading_until_its_guard_drops() {
        {
            let _cap = start_work(1, Work::Reading);
            let _held = vec![0u8; 2 * BYTES_PER_MB as usize];
            let error = check().unwrap_err();
            assert!(error.starts_with("the reading of the invoice needs more memory than its cap of 1 MB"), "{error}");
        }
        let _cap = start(1);
        let _held = vec![0u8; 2 * BYTES_PER_MB as usize];
        assert!(check().unwrap_err().starts_with("the render needs more memory"));
    }

    #[test]
    fn the_cap_of_a_merge_a_split_or_a_stamp_names_the_work_and_what_to_do() {
        for (work, error) in [
            (Work::Merge, "the merge needs more memory than its cap of 1 MB: raise the cap in the engine's options, or \
                merge the files in smaller groups"),
            (Work::Split, "the split needs more memory than its cap of 1 MB: raise the cap in the engine's options, or \
                split fewer pages at a time"),
            (Work::Stamp, "the stamp needs more memory than its cap of 1 MB: raise the cap in the engine's options, or \
                stamp the pages in smaller groups"),
        ] {
            let _cap = start_work(1, work);
            let _held = vec![0u8; 2 * BYTES_PER_MB as usize];
            assert_eq!(check().unwrap_err(), error);
        }
        let _cap = start(1);
        let _held = vec![0u8; 2 * BYTES_PER_MB as usize];
        assert!(check().unwrap_err().starts_with("the render needs more memory"), "the work ends with its cap");
    }

    #[test]
    fn the_cap_is_a_whole_number_of_megabytes_from_1_to_4096() {
        assert_eq!(cap_mb(None), Ok(1024));
        assert_eq!(cap_mb(Some(1.0)), Ok(1));
        assert_eq!(cap_mb(Some(4096.0)), Ok(4096));
        for (mb, shown) in [(0.0, "0"), (-1.0, "-1"), (4097.0, "4097"), (1.5, "1.5"), (f64::NAN, "NaN")] {
            let error = cap_mb(Some(mb)).unwrap_err();
            assert!(error.contains("from 1 to 4096") && error.contains(&format!("not {shown}:")), "{error}");
        }
    }
}
