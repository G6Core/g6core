//! Lower levels of detail and quality than the console build fixes, set in
//! memory at load: fewer draws for the processor, less work for the card.
//! The program on disk is not touched. Each place is compared first by
//! length and BLAKE3 hash (no bytes of the title are kept here); unless a
//! change's places hold what is expected (`game_scarlett_master.exe`
//! 1.0.2.1) nothing of it is written.
//!
//! Where the places and their meanings come from is said in `CREDITS.md`.
//!
//! - **Distances** (`G6_LOD_SCALE`, `G6_SMALL_CULL`, `G6_VEHICLE_LOD_BIAS`).
//!   The function that applies the settings, +0x22434a0, copies each of these
//!   into a global the engine reads; the copy is made to store the value
//!   asked for. The title stores 1.0 into the scale again later, so the
//!   globals are also looked at twice a second and put back. Editing the
//!   settings file alone changes nothing that lasts.
//! - **Levels** (`G6_TITLE_QUALITY=name=value,...`). Most quality levels are
//!   enums the settings file cannot hold (the build keeps no names for their
//!   values). Every reader asks for the settings through one jump, +0x504c1b0:
//!   it goes to code of ours that calls the title's getter and stores the
//!   levels asked for into the object it returns; the apply function's first
//!   instructions go through code of ours that stores them into the object
//!   being applied.
//!
//! `G6_QUALITY_LOG=1` logs the levels the title holds, a few times.
//!
//! The size the scene is drawn at is left alone: the Series S upscaler takes
//! 1280x720 only, and the title stops with its own message at another.

/// A place in the image: where, and the length and BLAKE3 hash (hex) of what
/// must be there.
pub struct Place {
    pub at: usize,
    pub len: usize,
    pub hash: &'static str,
}

/// `vmovss xmm0, [rsi+0xd4]` (`lodScale`) ; `vmovss [global], xmm0`.
const LOD_SCALE: Place = Place { at: 0x224_360a, len: 16, hash: "c2ece5fdb8bc433a1b08c9d087d91c06f4ec1e5b3ea6e19f43d507306538acbb" };
/// The same for `smallCullThreshold`.
const SMALL_CULL: Place = Place { at: 0x224_3651, len: 16, hash: "55595c4229f8f21a8feea4eb653b05d088e3fd84711c6df4f54bada883b05871" };
/// `vmovss xmm0, [rsi+0x184]` (`vehicleLodBias`) ; `call` its setter.
const VEHICLE_BIAS: Place = Place { at: 0x224_3720, len: 13, hash: "1e2d98e1dfae6dbd60a9855c513e995ce4f72d756ae5d824c4dc31b744996a8c" };
/// The jump to the getter of the live settings, the getter's first bytes,
/// and the apply function's.
const THUNK: Place = Place { at: 0x504_c1b0, len: 5, hash: "4d21dffbe5b12d76503597ab5f8b271d55e6a0e3f0836b319c8b45a893ca768b" };
const GETTER: Place = Place { at: 0x504_c1c0, len: 29, hash: "a41c5a418e97efc1fae714373b6f4f2549ee35c75831a647275bc06f871e6f78" };
const APPLY: Place = Place { at: 0x224_34a0, len: 21, hash: "dd0d5e1c58e2b559feffbd05a51521fd8b1afbe6dd5cc7cd704bcd22b0ff23ec" };
/// The apply function's first instructions, whole: what the jump replaces.
const PROLOGUE: usize = 8;

/// The distance detailed models reach, in metres, made of the LOD scale.
const LOD_METRES_GLOBAL: usize = 0x6b5_20b0;
/// The vehicle LOD bias's global, stored by its setter.
const VEHICLE_BIAS_GLOBAL: usize = 0x8fe_0850;
/// The settings manager's global, and the live settings in the object it
/// names.
const MANAGER_GLOBAL: usize = 0xaad_3ce0;
const LIVE: usize = 0xc98;

/// A level that can be set: its name in the title's settings, its offset in
/// the settings object, and the highest value it takes.
pub struct Level {
    pub name: &'static str,
    pub offset: usize,
    pub max: u32,
}

const fn level(name: &'static str, offset: usize, max: u32) -> Level {
    Level { name, offset, max }
}

pub const LEVELS: &[Level] = &[
    level("ambientLightingQuality", 0x44, 7),
    level("directionalShadowQuality", 0x50, 3),
    level("globalIlluminationQuality", 0x58, 7),
    level("hairQuality", 0x60, 7),
    level("lightingQuality", 0x64, 7),
    level("localShadowQuality", 0x68, 3),
    level("mirrorQuality", 0x6c, 7),
    level("particleQuality", 0x70, 7),
    level("reflectionQuality", 0x74, 7),
    level("taa", 0x7c, 2),
    level("tessellation", 0x80, 7),
    level("textureQuality", 0x84, 7),
    level("volumetricsQuality", 0x88, 7),
    level("waterQuality", 0x8c, 7),
    level("decalQuality", 0xb0, 7),
    level("computeScratchQuality", 0xcc, 3),
    level("particleLightingQuality", 0x128, 7),
    level("scatteringVolumeQuality", 0x148, 7),
    level("terrainQuality", 0x16c, 7),
    level("terrainShadowQuality", 0x170, 7),
    level("treeQuality", 0x178, 7),
    level("imposterQuality", 0x180, 7),
    level("volumetricsLightingQuality", 0x190, 7),
    level("volumetricsRaymarchQuality", 0x194, 3),
    level("waterLightingQuality", 0x19c, 7),
    level("waterReflectionQuality", 0x1ac, 7),
    level("waterRefractionQuality", 0x1b0, 7),
    level("waterSimulationQuality", 0x1b4, 7),
    level("waterTessellationQuality", 0x1bc, 7),
];

/// The distances asked for; `None` leaves the title's own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Distances {
    pub lod_scale: Option<f32>,
    pub small_cull: Option<f32>,
    pub vehicle_bias: Option<f32>,
}

/// A number within `range`; unset, empty or `off` is the title's own, as is
/// anything else (said).
pub fn number(name: &str, spec: Option<&str>, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    let text = spec.map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("off"))?;
    let value = text.parse::<f32>().ok().filter(|v| v.is_finite() && range.contains(v));
    if value.is_none() {
        tracing::warn!(spec = text, "{name}: expected {} to {}, or off; the title's own kept", range.start(), range.end());
    }
    value
}

/// `name=value,name=value` (names as in [`LEVELS`], case ignored): offsets and
/// values, or why not.
pub fn levels(spec: &str) -> Result<Vec<(usize, u32)>, String> {
    let mut stores: Vec<(usize, u32)> = Vec::new();
    for item in spec.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()) {
        let (name, value) = item.split_once('=').ok_or_else(|| format!("{item}: expected name=value"))?;
        let level = LEVELS
            .iter()
            .find(|l| l.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| format!("{}: not one of the levels offered", name.trim()))?;
        let value: u32 = value.trim().parse().map_err(|_| format!("{item}: the value is not a number"))?;
        if value > level.max {
            return Err(format!("{item}: at most {}", level.max));
        }
        stores.retain(|s| s.0 != level.offset);
        stores.push((level.offset, value));
    }
    Ok(stores)
}

/// The displacement from the end of an instruction at image offset `next` to
/// `to`.
fn rel(to: usize, next: usize) -> Option<[u8; 4]> {
    Some(i32::try_from(to as i64 - next as i64).ok()?.to_le_bytes())
}

/// Where the displacement ending at `end` of `bytes`, which stand at image
/// offset `at`, points.
fn target(at: usize, bytes: &[u8], end: usize) -> Option<usize> {
    let d = i32::from_le_bytes(bytes.get(end.checked_sub(4)?..end)?.try_into().ok()?);
    usize::try_from((at + end) as i64 + i64::from(d)).ok()
}

/// `mov eax, scale ; mov [global], eax ; vmovd xmm0, eax ; nop`: the call
/// that follows is handed the same value.
fn lod_code(at: usize, global: usize, scale: f32) -> Option<Vec<u8>> {
    let mut code = vec![0xb8];
    code.extend(scale.to_bits().to_le_bytes());
    code.extend([0x89, 0x05]);
    code.extend(rel(global, at + code.len() + 4)?);
    code.extend([0xc5, 0xf9, 0x6e, 0xc0, 0x90]);
    Some(code)
}

/// `mov dword [global], value`, filled up to `len` bytes with `nop`.
fn store_code(at: usize, global: usize, value: f32, len: usize) -> Option<Vec<u8>> {
    let mut code = vec![0xc7, 0x05];
    // The displacement counts from past the four bytes of the value.
    code.extend(rel(global, at + code.len() + 8)?);
    code.extend(value.to_bits().to_le_bytes());
    code.resize(len, 0x90);
    Some(code)
}

/// `mov dword [base + offset], value` for each store; `modrm` 0x80 for `rax`,
/// 0x81 for `rcx`.
fn stores_code(modrm: u8, stores: &[(usize, u32)]) -> Vec<u8> {
    let mut code = Vec::with_capacity(stores.len() * 10);
    for &(offset, value) in stores {
        code.extend([0xc7, modrm]);
        code.extend((offset as u32).to_le_bytes());
        code.extend(value.to_le_bytes());
    }
    code
}

/// The getter's stub at `stub`: `sub rsp, 28h ; call getter ; add rsp, 28h`,
/// the stores into the settings it returned, `ret`.
fn getter_stub(stub: usize, getter: usize, stores: &[(usize, u32)]) -> Option<Vec<u8>> {
    let mut code = vec![0x48, 0x83, 0xec, 0x28, 0xe8];
    code.extend(rel(getter, stub + 9)?);
    code.extend([0x48, 0x83, 0xc4, 0x28]);
    code.extend(stores_code(0x80, stores));
    code.push(0xc3);
    Some(code)
}

/// The apply function's stub at `stub`: the stores into the object it is
/// given, its own first instructions `prologue`, a jump to `back`.
fn apply_stub(stub: usize, back: usize, prologue: &[u8], stores: &[(usize, u32)]) -> Option<Vec<u8>> {
    let mut code = stores_code(0x81, stores);
    code.extend_from_slice(prologue);
    code.push(0xe9);
    let end = stub + code.len() + 4;
    code.extend(rel(back, end)?);
    Some(code)
}

/// The bytes at `place`, if they are the ones expected.
///
/// # Safety
/// The image of `size` bytes at `base` is mapped.
#[cfg(windows)]
unsafe fn expected<'a>(base: usize, size: usize, place: &Place) -> Result<&'a [u8], &'static str> {
    if place.at.checked_add(place.len).is_none_or(|end| end > size) {
        return Err("a place lies outside the program");
    }
    // SAFETY: inside the mapped image (checked above).
    let there = unsafe { std::slice::from_raw_parts((base + place.at) as *const u8, place.len) };
    if blake3::hash(there).to_hex().as_str() != place.hash {
        return Err("the program's bytes are not the ones expected (another build)");
    }
    Ok(there)
}

/// Writes `code` at `at`, leaving the protection as it was.
///
/// # Safety
/// `at` lies in the mapped image and no thread runs it yet.
#[cfg(windows)]
unsafe fn write(at: usize, code: &[u8]) -> Result<(), &'static str> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut old = 0;
    // SAFETY: the caller's range, given back its protection below.
    unsafe {
        if VirtualProtect(at as *const _, code.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("Windows would not make the program writable");
        }
        std::ptr::copy_nonoverlapping(code.as_ptr(), at as *mut u8, code.len());
        VirtualProtect(at as *const _, code.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, code.len());
    }
    Ok(())
}

/// Sets the distances asked for, all of them or none, and keeps them.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn set_distances(base: usize, size: usize, asked: Distances) -> Result<(), &'static str> {
    let mut writes: Vec<(usize, Vec<u8>)> = Vec::new();
    // Globals (image offsets) and what they are kept at.
    let mut held: Vec<(usize, f32)> = Vec::new();
    const FAR: &str = "a place is out of reach";
    if let Some(scale) = asked.lod_scale {
        // SAFETY: the caller's.
        let there = unsafe { expected(base, size, &LOD_SCALE) }?;
        let global = target(LOD_SCALE.at, there, 16).ok_or(FAR)?;
        writes.push((LOD_SCALE.at, lod_code(LOD_SCALE.at, global, scale).ok_or(FAR)?));
        held.push((global, scale));
        held.push((LOD_METRES_GLOBAL, scale.clamp(0.0, 1.0) * 950.0 + 50.0));
    }
    if let Some(threshold) = asked.small_cull {
        // SAFETY: the caller's.
        let there = unsafe { expected(base, size, &SMALL_CULL) }?;
        let global = target(SMALL_CULL.at, there, 16).ok_or(FAR)?;
        writes.push((SMALL_CULL.at, store_code(SMALL_CULL.at, global, threshold, SMALL_CULL.len).ok_or(FAR)?));
        held.push((global, threshold));
    }
    if let Some(bias) = asked.vehicle_bias {
        // SAFETY: the caller's.
        unsafe { expected(base, size, &VEHICLE_BIAS) }?;
        writes.push((VEHICLE_BIAS.at, store_code(VEHICLE_BIAS.at, VEHICLE_BIAS_GLOBAL, bias, VEHICLE_BIAS.len).ok_or(FAR)?));
        held.push((VEHICLE_BIAS_GLOBAL, bias));
    }
    if held.iter().any(|&(at, _)| at + 4 > size) {
        return Err("a global lies outside the program");
    }
    for (at, code) in writes {
        // SAFETY: compared above; nothing runs yet.
        unsafe { write(base + at, &code) }?;
    }
    if !held.is_empty() {
        let spawned = std::thread::Builder::new().name("g6-distances".into()).spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                for &(offset, value) in &held {
                    let at = (base + offset) as *mut u32;
                    // SAFETY: an aligned global in the data of the title's
                    // image, which stays mapped; the title reads and writes
                    // it with plain 32-bit loads and stores as well.
                    unsafe {
                        if at.read_volatile() != value.to_bits() {
                            at.write_volatile(value.to_bits());
                        }
                    }
                }
            }
        });
        if spawned.is_err() {
            return Err("no thread to keep the distances");
        }
    }
    Ok(())
}

/// Makes every reader of the settings see the levels in `stores`.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn set_levels(base: usize, size: usize, stores: &[(usize, u32)]) -> Result<(), &'static str> {
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, VirtualProtect};
    if stores.is_empty() {
        return Ok(());
    }
    // SAFETY: the caller's.
    let (thunk, apply) = unsafe {
        expected(base, size, &GETTER)?;
        (expected(base, size, &THUNK)?, expected(base, size, &APPLY)?)
    };
    if target(THUNK.at, thunk, 5) != Some(GETTER.at) {
        return Err("the jump does not lead to the getter");
    }
    let page = crate::tls::near(base, size).map_err(|_| "no room for code near the program")?;
    let stubs = page as usize;
    const FAR: &str = "the code of ours is out of reach";
    let getter = getter_stub(stubs, base + GETTER.at, stores).ok_or(FAR)?;
    let second = stubs + getter.len().next_multiple_of(16);
    let applied = apply_stub(second, base + APPLY.at + PROLOGUE, &apply[..PROLOGUE], stores).ok_or(FAR)?;
    if second - stubs + applied.len() > 4096 {
        return Err("too many levels for the page");
    }
    let mut to_getter = vec![0xe9];
    to_getter.extend(rel(stubs, base + THUNK.at + 5).ok_or(FAR)?);
    let mut to_apply = vec![0xe9];
    to_apply.extend(rel(second, base + APPLY.at + 5).ok_or(FAR)?);
    to_apply.extend([0x0f, 0x1f, 0x00]); // a nop to the prologue's end
    let mut old = 0;
    // SAFETY: a fresh page of our own, written, then made code.
    unsafe {
        std::ptr::copy_nonoverlapping(getter.as_ptr(), page, getter.len());
        std::ptr::copy_nonoverlapping(applied.as_ptr(), second as *mut u8, applied.len());
        if VirtualProtect(page.cast(), 4096, PAGE_EXECUTE_READ, &mut old) == 0 {
            return Err("Windows would not make our code runnable");
        }
        write(base + APPLY.at, &to_apply)?;
        write(base + THUNK.at, &to_getter)?;
    }
    Ok(())
}

/// Logs, some times in a run, the distances and levels the title holds
/// (`G6_QUALITY_LOG=1`).
#[cfg(windows)]
pub fn log_levels(base: usize) {
    let spawned = std::thread::Builder::new().name("g6-quality-log".into()).spawn(move || {
        let read = |at: usize| -> Option<u64> {
            use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
            use windows_sys::Win32::System::Threading::GetCurrentProcess;
            let mut value = 0u64;
            let mut done = 0;
            // SAFETY: the kernel checks the source; our own destination.
            let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, (&raw mut value).cast(), 8, &mut done) };
            (ok != 0).then_some(value)
        };
        for wait in [20u64, 40, 120, 240] {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            let live = read(base + MANAGER_GLOBAL)
                .filter(|&m| m != 0)
                .and_then(|m| read(m as usize + 8))
                .filter(|&m| m != 0)
                .map(|m| m as usize + LIVE);
            let Some(live) = live else {
                println!("quality        the title has no settings yet");
                continue;
            };
            let word = |offset: usize| read(live + offset).map(|v| v as u32);
            let number = |offset: usize| word(offset).map(f32::from_bits);
            let levels: Vec<String> = LEVELS
                .iter()
                .map(|l| format!("{}={}", l.name, word(l.offset).map_or("?".into(), |v| v.to_string())))
                .collect();
            println!(
                "quality        lodScale={:?} smallCullThreshold={:?} vehicleLodBias={:?} {}",
                number(0xd4),
                number(0x10c),
                number(0x184),
                levels.join(",")
            );
        }
    });
    if spawned.is_err() {
        println!("quality        no thread to log the levels");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_parse() {
        assert_eq!(number("x", Some("0.35"), 0.05..=1.0), Some(0.35));
        assert_eq!(number("x", Some("off"), 0.05..=1.0), None);
        assert_eq!(number("x", Some("2"), 0.05..=1.0), None);
        assert_eq!(number("x", None, 0.05..=1.0), None);
        assert_eq!(levels("directionalShadowQuality=1, localshadowquality = 0").unwrap(), [(0x50, 1), (0x68, 0)]);
        assert_eq!(levels("volumetricsQuality=2;volumetricsQuality=1").unwrap(), [(0x88, 1)]);
        assert_eq!(levels("").unwrap(), []);
        assert!(levels("directionalShadowQuality=4").is_err());
        assert!(levels("shadows=1").is_err());
        for (i, a) in LEVELS.iter().enumerate() {
            assert!(a.offset.is_multiple_of(4) && a.offset < 0x2a8);
            assert!(LEVELS[i + 1..].iter().all(|b| b.offset != a.offset && b.name != a.name));
        }
        for place in [LOD_SCALE, SMALL_CULL, VEHICLE_BIAS, THUNK, GETTER, APPLY] {
            assert!(place.hash.len() == 64 && place.hash.bytes().all(|b| b.is_ascii_hexdigit()), "{:#x}", place.at);
        }
    }

    #[test]
    fn the_codes_point_where_they_should() {
        let lod = lod_code(0x100, 0x9000, 0.35).unwrap();
        assert_eq!(lod.len(), 16);
        assert_eq!(f32::from_bits(u32::from_le_bytes(lod[1..5].try_into().unwrap())), 0.35);
        assert_eq!(target(0x100, &lod, 11), Some(0x9000));
        let store = store_code(0x200, 0x9004, 2.5, 13).unwrap();
        assert_eq!(store.len(), 13);
        assert_eq!(0x200 + 10 + i32::from_le_bytes(store[2..6].try_into().unwrap()) as usize, 0x9004);
        let g = getter_stub(0x1000, 0x2000, &[(0x50, 1)]).unwrap();
        assert_eq!(target(0x1000, &g, 9), Some(0x2000));
        let a = apply_stub(0x3000, 0x4008, &[0x90; PROLOGUE], &[(0x50, 1)]).unwrap();
        assert_eq!(target(0x3000, &a, a.len()), Some(0x4008));
    }

    /// A program of our own with the places' shape: after the levels are set,
    /// the getter returns the settings holding them and the apply function
    /// stores them and runs on.
    #[cfg(windows)]
    #[test]
    fn the_stubs_run() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualFree};
        // `lea rax, [settings] ; ret` as the getter; a prologue, its undoing
        // and `mov eax, [rcx+50h] ; ret` as the apply function.
        let apply: [u8; 20] = [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38, 0x48, 0x83, 0xc4, 0x38, 0x5b, 0x5d, 0x5f, 0x5e, 0x8b, 0x41, 0x50, 0xc3];
        // SAFETY: fresh memory of our own, written and run inside it.
        unsafe {
            let image = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as *mut u8;
            assert!(!image.is_null());
            let (getter_at, apply_at, settings) = (0x110usize, 0x200usize, image.add(0x800));
            let mut getter = vec![0x48, 0x8d, 0x05];
            getter.extend(rel(0x800, getter_at + 7).unwrap());
            getter.push(0xc3);
            std::ptr::copy_nonoverlapping(getter.as_ptr(), image.add(getter_at), getter.len());
            std::ptr::copy_nonoverlapping(apply.as_ptr(), image.add(apply_at), apply.len());
            let stores = [(0x50usize, 1u32), (0x68, 3)];
            let stubs = image.add(0x1000) as usize;
            let g = getter_stub(stubs, image as usize + getter_at, &stores).unwrap();
            let a = apply_stub(stubs + 0x100, image as usize + apply_at + PROLOGUE, &apply[..PROLOGUE], &stores).unwrap();
            std::ptr::copy_nonoverlapping(g.as_ptr(), stubs as *mut u8, g.len());
            std::ptr::copy_nonoverlapping(a.as_ptr(), (stubs + 0x100) as *mut u8, a.len());
            let mut jump = vec![0xe9];
            jump.extend(rel(stubs + 0x100, image as usize + apply_at + 5).unwrap());
            jump.extend([0x0f, 0x1f, 0x00]);
            write(image as usize + apply_at, &jump).unwrap();
            let get: extern "system" fn() -> *mut u8 = std::mem::transmute(stubs);
            let run: extern "system" fn(*mut u8) -> u32 = std::mem::transmute(image.add(apply_at));
            assert_eq!(get(), settings);
            assert_eq!(settings.add(0x68).cast::<u32>().read(), 3);
            let other = image.add(0xa00);
            assert_eq!(run(other), 1);
            assert_eq!(other.add(0x68).cast::<u32>().read(), 3);
            VirtualFree(image.cast(), 0, MEM_RELEASE);
        }
    }
}
