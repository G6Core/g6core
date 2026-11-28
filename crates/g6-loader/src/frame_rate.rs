//! The title's frame rate. The title asks for 30 frames a second, from a
//! setting of its own; with this, two places in its code that read the
//! setting, and one that makes the simulation's shortest step of it, are
//! changed in memory at load to read another rate. The program on disk is
//! not touched. Each place is compared first, by length and BLAKE3 hash (no
//! bytes of the title are kept here), and unless all three are the ones
//! expected (`game_scarlett_master.exe` 1.0.2.1) nothing is changed.
//!
//! What the title does with the setting (image offsets):
//!
//! - Two functions that apply the graphics settings, +0x1e0fb30 and
//!   +0x22434a0, make a frame time of the rate (`1e6 / rate` microseconds; 0
//!   and 1000 or more are its own "no limit", 1000 microseconds), which sets
//!   the frame interval it asks of the display and its own limiter
//!   (+0x120530).
//! - +0x2241fd0 reads the setting for the simulation's step: the real time
//!   since the last frame, at most 1/15 s and at least `1 / rate`. Left at
//!   30 while frames are made faster, every frame still moves game time by
//!   33.3 ms: the game runs too fast. So all three places change, or none.
//! - Scripts are handed the rate, and amounts the title adds once a frame
//!   are scaled by it (1.0 below 60 except 0.7 at 40, 0.5 from 60 on).

/// The rate the title is given: `None` leaves it as it is (30), 0 is its own
/// "no limit". `spec` is `G6_FPS`: unset or `off` or `0` for no limit, `30`
/// for the console's rate, else a rate up to 1000.
pub fn asked_rate(spec: Option<&str>) -> Option<u32> {
    match spec.map(str::trim) {
        None | Some("" | "off" | "0") => Some(0),
        Some(text) => match text.parse::<u32>() {
            Ok(30) => None,
            Ok(rate) if rate <= 1000 => Some(rate),
            _ => {
                tracing::warn!(spec = text, "G6_FPS: expected off, or frames a second up to 1000; the title's 30 kept");
                None
            }
        },
    }
}

/// Microseconds between the frames of our clock for a title given `rate`.
pub fn clock_interval_us(rate: u32) -> u64 {
    if rate == 0 || rate >= 1000 { 1000 } else { 1_000_000 / u64::from(rate) }
}

/// A read of the setting to change: its offset in the image, what it is, and
/// the length and BLAKE3 hash (hex) of the bytes there; the replacement goes
/// at their start.
pub struct Site {
    pub at: usize,
    pub kind: Kind,
    pub len: usize,
    pub hash: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `mov eax, [reg+210h]` before the frame time is made of it: becomes
    /// `mov eax, rate ; nop` (6 bytes).
    Load,
    /// The rate the simulation's shortest step is made of: becomes `mov eax,
    /// rate ; jmp` to the instruction that converts it (7 bytes).
    SimRate,
}

/// The three reads in `game_scarlett_master.exe` 1.0.2.1.
pub const SITES: [Site; 3] = [
    Site {
        at: 0x1e0fc62,
        kind: Kind::Load,
        len: 56,
        hash: "cd1788fdbef9991dd4f69d96f68c438bd9b739b149e532c4839db140f95ad6e7",
    },
    Site {
        at: 0x224359a,
        kind: Kind::Load,
        len: 58,
        hash: "dbf806417dd47b8d671825844b93516843e04d5c43cc3bc157cd473d9b905e50",
    },
    Site {
        at: 0x2241fdb,
        kind: Kind::SimRate,
        len: 25,
        hash: "8f23569c5501b2bf3c68aab953ce563647a47e6d2c872e4273b51a9d7f2365f1",
    },
];

/// What goes at a site of `kind` for `rate`.
fn replacement(kind: Kind, rate: u32) -> Vec<u8> {
    match kind {
        // mov eax, rate ; nop
        Kind::Load => {
            let r = rate.to_le_bytes();
            vec![0xb8, r[0], r[1], r[2], r[3], 0x90]
        }
        // mov eax, rate ; jmp +13 (20 bytes on from the site)
        Kind::SimRate => {
            let r = (if rate == 0 { 1000 } else { rate }).to_le_bytes();
            vec![0xb8, r[0], r[1], r[2], r[3], 0xeb, 0x0d]
        }
    }
}

/// Makes every site of `sites` in the image of `size` bytes at `base` load
/// `rate`, if all of them hold the bytes expected; else changes nothing and
/// says why.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply(base: usize, size: usize, rate: u32, sites: &[Site]) -> Result<(), &'static str> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    for site in sites {
        if site.len < replacement(site.kind, rate).len() || site.at.checked_add(site.len).is_none_or(|end| end > size) {
            return Err("a place lies outside the program");
        }
        // SAFETY: inside the mapped image (checked above).
        let there = unsafe { std::slice::from_raw_parts((base + site.at) as *const u8, site.len) };
        if blake3::hash(there).to_hex().as_str() != site.hash {
            return Err("the program's bytes are not the ones expected (another build)");
        }
    }
    let places: Vec<(*mut u8, Vec<u8>)> =
        sites.iter().map(|site| ((base + site.at) as *mut u8, replacement(site.kind, rate))).collect();
    // Every place made writable before any is written.
    let mut old = Vec::with_capacity(places.len());
    for (at, code) in &places {
        let mut before = 0;
        // SAFETY: bytes of the mapped image, given back their protection below.
        if unsafe { VirtualProtect(at.cast(), code.len(), PAGE_EXECUTE_READWRITE, &mut before) } == 0 {
            break;
        }
        old.push(before);
    }
    let writable = old.len() == places.len();
    if writable {
        for (at, code) in &places {
            // SAFETY: made writable above; nothing runs these bytes yet.
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), *at, code.len());
                FlushInstructionCache(GetCurrentProcess(), at.cast(), code.len());
            }
        }
    }
    // In reverse: where two places share a page, its first protection is
    // the last given back.
    for ((at, code), &before) in places.iter().zip(&old).rev() {
        let mut ignored = 0;
        // SAFETY: the protection the bytes had.
        unsafe { VirtualProtect(at.cast(), code.len(), before, &mut ignored) };
    }
    if writable { Ok(()) } else { Err("Windows would not make the program writable") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_asks_for_no_limit_unless_it_names_a_rate() {
        assert_eq!(asked_rate(None), Some(0));
        assert_eq!(asked_rate(Some("off")), Some(0));
        assert_eq!(asked_rate(Some(" 0 ")), Some(0));
        assert_eq!(asked_rate(Some("30")), None);
        assert_eq!(asked_rate(Some("60")), Some(60));
        assert_eq!(asked_rate(Some("1001")), None);
        assert_eq!(asked_rate(Some("fast")), None);
        assert_eq!(clock_interval_us(0), 1000);
        assert_eq!(clock_interval_us(60), 16666);
        assert_eq!(clock_interval_us(1000), 1000);
    }

    #[test]
    fn the_replacements_load_the_rate_and_the_sites_are_hashes() {
        let code = replacement(Kind::SimRate, 60);
        assert_eq!(code.len() + usize::from(code[6]), 20, "the jump lands 20 bytes on");
        assert_eq!(replacement(Kind::Load, 60), [0xb8, 60, 0, 0, 0, 0x90]);
        assert_eq!(replacement(Kind::SimRate, 0)[1..5], 1000u32.to_le_bytes());
        for site in &SITES {
            assert!(site.hash.len() == 64 && site.hash.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(site.len >= replacement(site.kind, 60).len());
        }
    }

    #[cfg(windows)]
    #[test]
    fn all_sites_take_the_rate_or_none_does() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualFree};
        let site = |at: usize, kind: Kind, bytes: &[u8]| Site {
            at,
            kind,
            len: bytes.len(),
            hash: Box::leak(blake3::hash(bytes).to_hex().to_string().into_boxed_str()),
        };
        // Bytes of our own (int3s), and the simulation's read as a function:
        // 20 bytes, then vcvtsi2ss xmm0, xmm0, rax; the replacement jumps
        // over the 20.
        let load: Vec<u8> = (0..56).map(|n| if n % 7 == 0 { 0x90 } else { 0xcc }).collect();
        let mut sim = vec![0xcc_u8; 20];
        sim.extend([0xc4, 0xe1, 0xfa, 0x2a, 0xc0]);
        // SAFETY: fresh memory of our own, written and run inside it.
        unsafe {
            let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as *mut u8;
            assert!(!place.is_null());
            std::ptr::copy_nonoverlapping(load.as_ptr(), place.add(0x100), load.len());
            std::ptr::copy_nonoverlapping(sim.as_ptr(), place.add(0x300), sim.len());
            place.add(0x300 + sim.len()).write(0xc3);
            let read = |at: usize, n: usize| std::slice::from_raw_parts(place.add(at), n).to_vec();
            // One site that differs, or lies outside: nothing is written.
            let mut other = load.clone();
            other[2] = 0x14;
            for bad in [site(0x200, Kind::Load, &other), site(0xfff0, Kind::Load, &load)] {
                let sites = [site(0x100, Kind::Load, &load), bad, site(0x300, Kind::SimRate, &sim)];
                assert!(apply(place as usize, 0x10000, 60, &sites).is_err());
                assert_eq!(read(0x100, load.len()), load);
                assert_eq!(read(0x300, sim.len()), sim);
            }
            let sites = [site(0x100, Kind::Load, &load), site(0x300, Kind::SimRate, &sim)];
            apply(place as usize, 0x10000, 60, &sites).unwrap();
            assert_eq!(read(0x100, 6), replacement(Kind::Load, 60));
            assert_eq!(read(0x106, load.len() - 6), load[6..]);
            let rate: extern "system" fn() -> f32 = std::mem::transmute(place.add(0x300));
            assert_eq!(rate(), 60.0);
            VirtualFree(place.cast(), 0, MEM_RELEASE);
        }
    }
}
