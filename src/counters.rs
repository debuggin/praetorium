//! What the system itself counts of its disks and its graphics card, for all programs together.

use crate::load::{Disk, Gpu};
use std::collections::HashMap;

/// Reads the counters that Windows keeps, those that its own monitor shows. The graphics card itself is not asked: a program
/// that does counts from then on as one that uses it.
#[cfg(windows)]
pub struct Counters {
    query: windows_sys::Win32::System::Performance::PDH_HQUERY,
    counters: [windows_sys::Win32::System::Performance::PDH_HCOUNTER; 5],
}

#[cfg(windows)]
impl Counters {
    pub fn new() -> Self {
        use windows_sys::Win32::System::Performance::*;
        // By their English names, which every Windows knows whatever language it speaks.
        const NAMES: [&str; 5] = [
            r"\PhysicalDisk(*)\% Idle Time",
            r"\PhysicalDisk(*)\Disk Read Bytes/sec",
            r"\PhysicalDisk(*)\Disk Write Bytes/sec",
            r"\GPU Engine(*)\Utilization Percentage",
            r"\GPU Adapter Memory(*)\Dedicated Usage",
        ];
        let mut query = std::ptr::null_mut();
        // SAFETY: the pointers are to live locals, and the names end with a zero. What fails leaves a null, which only
        // makes the later calls fail.
        unsafe {
            PdhOpenQueryW(std::ptr::null(), 0, &mut query);
            let counters = NAMES.map(|name| {
                let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
                let mut counter = std::ptr::null_mut();
                PdhAddEnglishCounterW(query, name.as_ptr(), 0, &mut counter);
                counter
            });
            PdhCollectQueryData(query);
            Self { query, counters }
        }
    }

    /// The mean since the last look.
    pub fn look(&mut self) -> (Vec<Disk>, Option<Gpu>) {
        // SAFETY: the query is open as long as this lives.
        unsafe { windows_sys::Win32::System::Performance::PdhCollectQueryData(self.query) };
        let [idle, read, written, engines, card] = self.counters.map(values);
        let [read, written] = [read, written].map(|all| all.into_iter().collect::<HashMap<_, _>>());
        let of = |all: &HashMap<String, f64>, name: &str| all.get(name).copied().unwrap_or(0.0);
        let disks = idle.iter().map(|(name, idle)| (name.clone(), *idle, of(&read, name), of(&written, name)));
        let there = !card.is_empty();
        let used = card.iter().map(|(_, used)| used).sum::<f64>();
        (physical(disks), there.then(|| gpu(engines, Some(used as u64))))
    }

    pub fn untold() -> Option<&'static str> {
        None
    }
}

/// All instances of a counter with their values.
#[cfg(windows)]
fn values(counter: windows_sys::Win32::System::Performance::PDH_HCOUNTER) -> Vec<(String, f64)> {
    use windows_sys::Win32::System::Performance::*;
    let (mut size, mut count) = (0u32, 0u32);
    // SAFETY: the first call has no buffer and only says how large it must be; the second is given one of that size, aligned
    // for what is put into it. The names lie in that buffer and end with a zero.
    unsafe {
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) != PDH_MORE_DATA {
            return Vec::new();
        }
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
            return Vec::new();
        }
        let items = std::slice::from_raw_parts(items, count as usize);
        let valid = items.iter().filter(|item| matches!(item.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA));
        let named = valid.map(|item| {
            let length = (0..).take_while(|at| *item.szName.add(*at) != 0).count();
            (String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, length)), item.FmtValue.Anonymous.doubleValue)
        });
        named.collect()
    }
}

#[cfg(windows)]
impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: it was opened by `new` and is closed once.
        unsafe { windows_sys::Win32::System::Performance::PdhCloseQuery(self.query) };
    }
}

/// The disks as Windows counts them, each as the counters name it (`0 C:`, `1 D: E:`, or `2` for one without a drive), its
/// idle time in percent, and the bytes read and written in a second.
pub fn physical(counted: impl IntoIterator<Item = (String, f64, f64, f64)>) -> Vec<Disk> {
    let disks =
        counted.into_iter().filter(|(name, ..)| !name.eq_ignore_ascii_case("_total")).map(|(name, idle, read, written)| {
            let name = name.split_once(' ').map_or_else(|| format!("disk {name}"), |(_, drives)| drives.to_string());
            Disk { name, busy: (100.0 - idle).clamp(0.0, 100.0), read, written }
        });
    let mut disks: Vec<Disk> = disks.collect();
    disks.sort_by(|a, b| a.name.cmp(&b.name));
    disks
}

/// How busy a card is, from the parts of it that each program keeps busy, as in `pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3D`.
/// A card is as busy as its busiest part, which is also how the monitor of Windows sees it.
pub fn gpu(engines: impl IntoIterator<Item = (String, f64)>, memory: Option<u64>) -> Gpu {
    let mut parts: HashMap<String, f64> = HashMap::new();
    let mut by: HashMap<u32, f64> = HashMap::new();
    for (name, value) in engines.into_iter().filter(|(_, value)| *value > 0.0) {
        let Some((pid, part)) = name.strip_prefix("pid_").and_then(|rest| rest.split_once('_')) else { continue };
        *parts.entry(part.to_string()).or_default() += value;
        if let Ok(pid) = pid.parse() {
            let most = by.entry(pid).or_default();
            *most = most.max(value);
        }
    }
    Gpu { busy: parts.into_values().fold(0.0, f64::max).min(100.0), memory, by }
}

/// Reads what the kernel counts; that is of the whole machine in a container too.
#[cfg(target_os = "linux")]
pub struct Counters {
    /// When it was read, and for each disk the milliseconds it was busy, and the sectors read and written.
    last: Option<(std::time::Instant, HashMap<String, [u64; 3]>)>,
}

#[cfg(target_os = "linux")]
impl Counters {
    pub fn new() -> Self {
        Self { last: None }
    }

    /// The mean since the last look.
    pub fn look(&mut self) -> (Vec<Disk>, Option<Gpu>) {
        let text = std::fs::read_to_string("/proc/diskstats").unwrap_or_default();
        // The kernel lists whole disks here, without their parts. Those that only stand for others are left out.
        let whole = |name: &str| {
            !["loop", "ram", "zram", "dm-", "md"].iter().any(|start| name.starts_with(start))
                && std::path::Path::new("/sys/block").join(name).exists()
        };
        let now: HashMap<String, [u64; 3]> = disks(&text).filter(|(name, _)| whole(name)).collect();
        let before = self.last.replace((std::time::Instant::now(), now.clone()));
        let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        let disks = before.map(|(at, before)| each(&before, &now, at.elapsed().as_secs_f64(), &mounts));
        (disks.unwrap_or_default(), card())
    }

    pub fn untold() -> Option<&'static str> {
        card()
            .is_none()
            .then_some("The load of the graphics card is not told: on Linux only the driver of AMD's cards writes it down.")
    }
}

#[cfg(any(target_os = "linux", test))]
fn disks(text: &str) -> impl Iterator<Item = (String, [u64; 3])> {
    text.lines().filter_map(|line| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let number = |at: usize| parts.get(at)?.parse::<u64>().ok();
        Some((parts.get(2)?.to_string(), [number(12)?, number(5)?, number(9)?]))
    })
}

/// What each disk did between two looks. It is named by where it is mounted, with the shortest such place, and by its own name.
#[cfg(any(target_os = "linux", test))]
fn each(before: &HashMap<String, [u64; 3]>, now: &HashMap<String, [u64; 3]>, seconds: f64, mounts: &str) -> Vec<Disk> {
    if seconds <= 0.0 {
        return Vec::new();
    }
    let place = |disk: &str| {
        let on = mounts.lines().filter_map(|line| {
            let mut parts = line.split(' ');
            let (device, place) = (parts.next()?.strip_prefix("/dev/")?, parts.next()?);
            // Its parts are `sda1`, or `nvme0n1p1`; another disk `sdab` begins alike.
            let part = device.strip_prefix(disk)?;
            part.chars().all(|c| c.is_ascii_digit() || c == 'p').then_some(place)
        });
        on.min_by_key(|place| place.len())
    };
    let disks = now.iter().filter_map(|(name, now)| {
        let before = before.get(name)?;
        let [busy, read, written] = [0, 1, 2].map(|at| now[at].saturating_sub(before[at]) as f64 / seconds);
        let name = place(name).map_or_else(|| name.clone(), |place| format!("{place} ({name})"));
        // A sector is 512 bytes here, whatever the disk itself has.
        Some(Disk { name, busy: (busy / 10.0).min(100.0), read: read * 512.0, written: written * 512.0 })
    });
    let mut disks: Vec<Disk> = disks.collect();
    disks.sort_by(|a, b| a.name.cmp(&b.name));
    disks
}

#[cfg(target_os = "linux")]
fn card() -> Option<Gpu> {
    let cards = std::fs::read_dir("/sys/class/drm").ok()?.flatten().map(|entry| entry.path().join("device"));
    let number = |file: std::path::PathBuf| std::fs::read_to_string(file).ok()?.trim().parse::<u64>().ok();
    let told = cards.filter_map(|card| Some((number(card.join("gpu_busy_percent"))?, number(card.join("mem_info_vram_used")))));
    let (busy, memory) = told.max_by_key(|(busy, _)| *busy)?;
    Some(Gpu { busy: busy as f64, memory, by: HashMap::new() })
}

/// Nobody has found out yet how macOS tells this.
#[cfg(not(any(windows, target_os = "linux")))]
pub struct Counters;

#[cfg(not(any(windows, target_os = "linux")))]
impl Counters {
    pub fn new() -> Self {
        Self
    }

    pub fn look(&mut self) -> (Vec<Disk>, Option<Gpu>) {
        (Vec::new(), None)
    }

    pub fn untold() -> Option<&'static str> {
        Some("The load of disks and graphics card is not told on this system yet.")
    }
}

impl Default for Counters {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernels_table_of_disks_is_read() {
        let before = "8 0 sda 100 0 2000 50 10 0 4000 20 0 500 70\n 259 0 nvme0n1 1 0 8 1 1 0 8 1 0 100 2\n 8 16 sdb 0 0 0 0 0 0 0 0 0 0 0";
        let now = "8 0 sda 200 0 4048 90 10 0 4000 20 0 1500 70\n 259 0 nvme0n1 1 0 8 1 9 0 2056 1 0 200 2\n 8 32 sdc 9 0 9 0 0 0 0 0 0 9 0";
        let mounts = "/dev/sda1 /boot/efi vfat rw 0 0\n/dev/sda2 / ext4 rw 0 0\n/dev/sdab1 /x ext4 rw 0 0\n/dev/nvme0n1p1 /home ext4 rw 0 0";
        let disk = |name: &str, busy, read, written| Disk { name: name.into(), busy, read, written };
        let (before, now) = (disks(before).collect(), disks(now).collect());
        assert_eq!(
            each(&before, &now, 2.0, mounts),
            [disk("/ (sda)", 50.0, 524_288.0, 0.0), disk("/home (nvme0n1)", 5.0, 0.0, 524_288.0)],
            "one has gone, and one that is new has nothing to be compared with"
        );
        assert_eq!(each(&before, &now, 2.0, "")[1].name, "sda", "not mounted, it has its own name");
    }

    #[test]
    fn each_disk_of_windows_has_its_own_numbers() {
        let counted = [("1 D: E:", 80.0, 5.0, 6.0), ("_Total", 90.0, 5.0, 6.0), ("2", 100.0, 0.0, 0.0), ("0 C:", 99.0, 0.0, 1.0)];
        let disks = physical(counted.map(|(name, idle, read, written)| (name.to_string(), idle, read, written)));
        let told: Vec<_> = disks.iter().map(|disk| (disk.name.as_str(), disk.busy, disk.read)).collect();
        assert_eq!(told, [("C:", 1.0, 0.0), ("D: E:", 20.0, 5.0), ("disk 2", 0.0, 0.0)]);
    }

    #[test]
    fn a_card_is_as_busy_as_its_busiest_part() {
        let engine = |pid: u32, part: &str, busy: f64| (format!("pid_{pid}_luid_0x0_0x1_phys_0_eng_{part}"), busy);
        let all = [engine(7, "0_engtype_3D", 30.0), engine(9, "0_engtype_3D", 25.0), engine(9, "5_engtype_Copy", 40.0)];
        let gpu = gpu(all, Some(1));
        assert_eq!((gpu.busy, gpu.by[&7], gpu.by[&9]), (55.0, 30.0, 40.0));
    }
}
