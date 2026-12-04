//! Reads of title memory by the processor, with the loads made for
//! write-combined memory.
//!
//! The title asks for most of what its graphics processor reads as
//! write-combined memory (9 GB of 32 MB blocks in a run, and the 174 MB heap
//! its shaders write). The processor does not cache such memory: ordinary
//! loads, the kernel's in `ReadProcessMemory` among them, fetch it a few
//! bytes at a time (measured on this machine's EPYC: 140 MB/s through the
//! kernel). `MOVNTDQA` takes a whole line at once (3.3 GB/s there), and on
//! ordinary memory is an ordinary load.
//!
//! A source page that is not there ends the copy with `false`, as the
//! kernel's read did: the copy loops are our own instructions between two
//! labels, and the exception handler of `crate::watch` sends a fault among
//! them to the way out. `G6_STREAM_READS=0` reads through the kernel.

use std::sync::OnceLock;

core::arch::global_asm!(
    ".globl g6_stream_blocks",
    ".globl g6_stream_bytes",
    ".globl g6_stream_fault",
    ".globl g6_stream_end",
    ".p2align 4",
    // rcx: source, a multiple of 32; rdx: destination; r8: blocks of 32.
    // Leaf code that leaves the stack and the preserved registers alone.
    "g6_stream_blocks:",
    "  cmp r8, 4",
    "  jb .Lg6_stream_one",
    ".Lg6_stream_four:",
    "  vmovntdqa ymm0, ymmword ptr [rcx]",
    "  vmovntdqa ymm1, ymmword ptr [rcx + 32]",
    "  vmovntdqa ymm2, ymmword ptr [rcx + 64]",
    "  vmovntdqa ymm3, ymmword ptr [rcx + 96]",
    "  vmovdqu ymmword ptr [rdx], ymm0",
    "  vmovdqu ymmword ptr [rdx + 32], ymm1",
    "  vmovdqu ymmword ptr [rdx + 64], ymm2",
    "  vmovdqu ymmword ptr [rdx + 96], ymm3",
    "  add rcx, 128",
    "  add rdx, 128",
    "  sub r8, 4",
    "  cmp r8, 4",
    "  jae .Lg6_stream_four",
    ".Lg6_stream_one:",
    "  test r8, r8",
    "  jz .Lg6_stream_done",
    "  vmovntdqa ymm0, ymmword ptr [rcx]",
    "  vmovdqu ymmword ptr [rdx], ymm0",
    "  add rcx, 32",
    "  add rdx, 32",
    "  dec r8",
    "  jmp .Lg6_stream_one",
    ".Lg6_stream_done:",
    "  vzeroupper",
    "  mov eax, 1",
    "  ret",
    // rcx: source; rdx: destination; r8: bytes, at least one.
    "g6_stream_bytes:",
    ".Lg6_stream_byte:",
    "  mov al, byte ptr [rcx]",
    "  mov byte ptr [rdx], al",
    "  inc rcx",
    "  inc rdx",
    "  dec r8",
    "  jnz .Lg6_stream_byte",
    "  mov eax, 1",
    "  ret",
    "g6_stream_fault:",
    "  vzeroupper",
    "  xor eax, eax",
    "  ret",
    "g6_stream_end:",
);

unsafe extern "system" {
    fn g6_stream_blocks(from: *const u8, to: *mut u8, blocks: usize) -> u32;
    fn g6_stream_bytes(from: *const u8, to: *mut u8, bytes: usize) -> u32;
    fn g6_stream_fault();
    fn g6_stream_end();
}

/// Whether title memory is read by the processor.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("G6_STREAM_READS").is_none_or(|v| v != "0")
            && std::arch::is_x86_feature_detected!("avx2");
        if on {
            crate::watch::install();
        }
        on
    })
}

/// Where a thread that faulted at `at` goes on, if it faulted in the copies
/// here.
pub(crate) fn way_out(at: usize) -> Option<usize> {
    let from = g6_stream_blocks as unsafe extern "system" fn(*const u8, *mut u8, usize) -> u32 as usize;
    let fault = g6_stream_fault as unsafe extern "system" fn() as usize;
    let end = g6_stream_end as unsafe extern "system" fn() as usize;
    (from..end).contains(&at).then_some(fault)
}

/// Copies `len` bytes from `src` to `dst`; false if a source page cannot be
/// read (then some of the destination may have been written).
///
/// # Safety
/// `dst` is mapped writable memory of `len` bytes (or memory whose write
/// faults a handler resolves, as the guards of `crate::watch` do), and the
/// processor has AVX2 ([`on`]).
pub(crate) unsafe fn copy(src: *const u8, dst: *mut u8, len: usize) -> bool {
    if len == 0 {
        return true;
    }
    // The loads from write-combined memory are not ordered with what came
    // before them, and a line the processor still holds from an earlier one
    // may be older than the memory: a full fence ends both.
    // SAFETY: no operands.
    unsafe { std::arch::x86_64::_mm_mfence() };
    let early = src as usize & 31;
    let mut done = 0;
    let mut line = [0u8; 32];
    // Part of the first line: through a line of our own.
    if early != 0 {
        let take = (32 - early).min(len);
        // SAFETY: the line that holds `src` lies in its page; ours has room.
        if unsafe { g6_stream_blocks(src.sub(early), line.as_mut_ptr(), 1) } == 0 {
            return false;
        }
        // SAFETY: the caller's destination; `take` bytes within the line.
        if unsafe { g6_stream_bytes(line.as_ptr().add(early), dst, take) } == 0 {
            return false;
        }
        done = take;
    }
    let blocks = (len - done) / 32;
    if blocks != 0 {
        // SAFETY: whole lines within both ranges; the source is now a
        // multiple of 32.
        if unsafe { g6_stream_blocks(src.add(done), dst.add(done), blocks) } == 0 {
            return false;
        }
        done += blocks * 32;
    }
    if done < len {
        // SAFETY: as for the first line; the line holds the range's end.
        if unsafe { g6_stream_blocks(src.add(done), line.as_mut_ptr(), 1) } == 0 {
            return false;
        }
        // SAFETY: the caller's destination, to its end.
        if unsafe { g6_stream_bytes(line.as_ptr(), dst.add(done), len - done) } == 0 {
            return false;
        }
    }
    // Stores into upload memory are out before the card is told of them.
    // SAFETY: no operands.
    unsafe { std::arch::x86_64::_mm_sfence() };
    true
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect,
    };

    /// Every start within a line and every short length, and long ones:
    /// the bytes asked for and none beyond them.
    #[test]
    fn copies_exactly_what_is_asked() {
        if !super::on() {
            return;
        }
        for combined in [0u32, 0x400] {
            // SAFETY: a fresh allocation, released below.
            let from = unsafe {
                VirtualAlloc(std::ptr::null(), 1 << 16, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE | combined)
            }
            .cast::<u8>();
            assert!(!from.is_null());
            for i in 0..1usize << 16 {
                // SAFETY: inside the allocation.
                unsafe { from.add(i).write((i * 131 + 7) as u8) };
            }
            let mut to = vec![0u8; 1 << 16];
            let lengths: Vec<usize> = (0..100).chain([255, 256, 257, 511, 512, 4096, 20_000]).collect();
            for early in 0..40 {
                for &len in &lengths {
                    to.fill(0xee);
                    // SAFETY: both ranges inside their allocations.
                    assert!(unsafe { super::copy(from.add(early), to.as_mut_ptr().add(8), len) });
                    for i in 0..len {
                        assert_eq!(to[8 + i], ((early + i) * 131 + 7) as u8, "{early}+{len} at {i}");
                    }
                    assert!(to[..8].iter().chain(&to[8 + len..8 + len + 64]).all(|&b| b == 0xee), "{early}+{len}");
                }
            }
            // SAFETY: the allocation above.
            unsafe { VirtualFree(from.cast(), 0, MEM_RELEASE) };
        }
    }

    /// A page that cannot be read ends the copy with `false`, wherever in
    /// the range it lies.
    #[test]
    fn a_page_that_cannot_be_read_ends_the_copy() {
        if !super::on() {
            return;
        }
        const PAGE: usize = 4096;
        // SAFETY: a fresh allocation of three pages, the middle one closed.
        let from = unsafe { VirtualAlloc(std::ptr::null(), 3 * PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) }.cast::<u8>();
        assert!(!from.is_null());
        let mut old = 0;
        // SAFETY: the middle page of the allocation.
        assert!(unsafe { VirtualProtect(from.wrapping_add(PAGE).cast(), PAGE, PAGE_NOACCESS, &mut old) } != 0);
        let mut to = vec![0u8; 3 * PAGE];
        for (start, len) in [(PAGE, 1), (PAGE, PAGE), (PAGE - 1, 2), (PAGE - 100, 4096), (5, 2 * PAGE), (2 * PAGE - 1, 10)] {
            // SAFETY: a destination with room.
            assert!(!unsafe { super::copy(from.add(start), to.as_mut_ptr(), len) }, "{start}+{len}");
        }
        for (start, len) in [(0, PAGE), (PAGE - 1, 1), (2 * PAGE, PAGE), (2 * PAGE + 3, 99)] {
            // SAFETY: as above.
            assert!(unsafe { super::copy(from.add(start), to.as_mut_ptr(), len) }, "{start}+{len}");
        }
        // SAFETY: the allocation above.
        unsafe { VirtualFree(from.cast(), 0, MEM_RELEASE) };
    }
}
