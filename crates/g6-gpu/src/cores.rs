//! A processor core for the thread that submits. A frame waits for that
//! thread longer than for any other, while the title's recording threads and
//! our own keep the other logical processors busy: on a core it shares, it
//! runs at a part of its pace.

use windows_sys::Win32::System::SystemInformation::{GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, SetProcessDefaultCpuSets, SetThreadSelectedCpuSets,
};

/// `G6_SUBMIT_CORE`: `1` keeps the first logical processor of one core for
/// the submitting thread and leaves the core's other one idle; `2` lets it
/// move between both; anything else leaves the processors to the system.
fn asked() -> u8 {
    match std::env::var("G6_SUBMIT_CORE").as_deref() {
        Ok("1") => 1,
        Ok("2") => 2,
        _ => 0,
    }
}

/// Of the system's processor sets as (id, core), the ids of the first core's
/// and of all the others; `None` with fewer than three cores, which leave
/// too little for everything else.
fn split(sets: &[(u32, u8)]) -> Option<(Vec<u32>, Vec<u32>)> {
    let core = sets.first()?.1;
    let (mine, others): (Vec<(u32, u8)>, Vec<(u32, u8)>) = sets.iter().partition(|s| s.1 == core);
    let mut cores: Vec<u8> = sets.iter().map(|s| s.1).collect();
    cores.sort_unstable();
    cores.dedup();
    (cores.len() >= 3).then(|| (mine.iter().map(|s| s.0).collect(), others.iter().map(|s| s.0).collect()))
}

fn sets() -> Vec<(u32, u8)> {
    let mut bytes = 0;
    // SAFETY: a sizing call.
    unsafe { GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, std::ptr::null_mut(), 0) };
    // Words, for the entries' alignment.
    let mut room = vec![0u64; (bytes as usize).div_ceil(8)];
    // SAFETY: room for `bytes` bytes.
    let ok = unsafe {
        GetSystemCpuSetInformation(room.as_mut_ptr().cast(), bytes, &mut bytes, std::ptr::null_mut(), 0)
    };
    let mut found = Vec::new();
    if ok == 0 {
        return found;
    }
    let mut at = 0;
    while at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= bytes as usize {
        // SAFETY: an entry the system wrote, wholly within `bytes`.
        let entry = unsafe {
            std::ptr::read_unaligned(room.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_CPU_SET_INFORMATION>())
        };
        if entry.Size == 0 {
            break;
        }
        // SAFETY: the one kind of entry there is (type 0) holds this.
        let set = unsafe { entry.Anonymous.CpuSet };
        if entry.Type == 0 {
            found.push((set.Id, set.CoreIndex));
        }
        at += entry.Size as usize;
    }
    found
}

/// Called at each submission: the first thread to arrive gets the core, and
/// every thread without a choice of its own the rest.
pub(crate) fn submitting() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mode = asked();
        if mode == 0 {
            return;
        }
        let Some((mine, others)) = split(&sets()) else {
            tracing::warn!("fewer than three processor cores: none is kept for the submitting thread");
            return;
        };
        let mine = if mode == 1 { &mine[..1] } else { &mine[..] };
        // SAFETY: our own process and thread, and ids the system gave.
        let ok = unsafe {
            SetProcessDefaultCpuSets(GetCurrentProcess(), others.as_ptr(), others.len() as u32) != 0
                && SetThreadSelectedCpuSets(GetCurrentThread(), mine.as_ptr(), mine.len() as u32) != 0
        };
        tracing::info!(ok, mine = ?mine, others = ?others, "a processor core kept for the submitting thread (G6_SUBMIT_CORE)");
    });
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn the_first_core_is_set_apart() {
        let sets = [(256, 0), (257, 0), (258, 2), (259, 2), (260, 4), (261, 4)];
        assert_eq!(split(&sets), Some((vec![256, 257], vec![258, 259, 260, 261])));
        assert_eq!(split(&sets[..4]), None);
        assert_eq!(split(&[]), None);
    }

    #[test]
    fn this_pc_has_processor_sets() {
        assert!(!super::sets().is_empty());
    }
}
