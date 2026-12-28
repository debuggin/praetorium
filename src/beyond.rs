//! Praetorium in WSL, or in a container there, sees only the Linux part of the PC. A program of Windows, started from there,
//! sees all of it. One runs as long as praetorium does and answers a look for each line it is given; it only asks.

use crate::counters::{gpu, physical};
use crate::load::{Program, Programs, Whole};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What it is asked, by names that are the same in every language of Windows. A look costs Windows about 0.4 s of one
/// processor, nearly all of it for the list of programs.
const ASK: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Ask($what) { Get-CimInstance -Query $what }
function Say($line) { [Console]::Out.WriteLine($line) }
$zero = [DateTime]'1970-01-01'
while ($null -ne [Console]::In.ReadLine()) {
  Ask 'SELECT PercentIdleTime FROM Win32_PerfFormattedData_PerfOS_Processor WHERE Name="_Total"' | % { Say "cpu|$(100 - $_.PercentIdleTime)" }
  Ask 'SELECT NumberOfLogicalProcessors FROM Win32_ComputerSystem' | % { Say "threads|$($_.NumberOfLogicalProcessors)" }
  Ask 'SELECT TotalVisibleMemorySize, FreePhysicalMemory FROM Win32_OperatingSystem' | % { Say "memory|$($_.TotalVisibleMemorySize)|$($_.FreePhysicalMemory)" }
  Ask 'SELECT Name, PercentIdleTime, DiskReadBytesPersec, DiskWriteBytesPersec FROM Win32_PerfFormattedData_PerfDisk_PhysicalDisk' | % { Say "disk|$($_.Name)|$($_.PercentIdleTime)|$($_.DiskReadBytesPersec)|$($_.DiskWriteBytesPersec)" }
  Ask 'SELECT DedicatedUsage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory' | % { Say "card|$($_.DedicatedUsage)" }
  Ask 'SELECT Name, UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine WHERE UtilizationPercentage > 0' | % { Say "engine|$($_.Name)|$($_.UtilizationPercentage)" }
  foreach ($p in Ask 'SELECT ProcessId, ParentProcessId, CreationDate, KernelModeTime, UserModeTime, WorkingSetSize, Name FROM Win32_Process') {
    $began = if ($p.CreationDate) { [long](($p.CreationDate.ToUniversalTime() - $zero).TotalSeconds) } else { 0 }
    Say "program|$($p.ProcessId)|$($p.ParentProcessId)|$began|$([long](($p.KernelModeTime + $p.UserModeTime) / 10000))|$($p.WorkingSetSize)|$($p.Name)"
  }
  Say 'end'
}
"#;

#[derive(Debug, Default, Clone)]
pub struct Seen {
    pub at: Option<Instant>,
    pub whole: Whole,
    pub programs: Programs,
}

pub struct Beyond {
    child: Child,
    asks: ChildStdin,
    asked: Instant,
    count: u64,
    /// How many answers there were, and the last.
    heard: Arc<Mutex<(u64, Arc<Seen>)>>,
}

/// So long lies at least between two looks.
const REST: Duration = Duration::from_secs(5);

/// Whether this is the Linux of WSL.
pub fn in_wsl() -> bool {
    cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/sys/kernel/osrelease").is_ok_and(|name| name.to_lowercase().contains("microsoft"))
}

/// Windows' own PowerShell, wherever the disk of Windows is mounted.
fn shell() -> Option<PathBuf> {
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let places = mounts.lines().filter_map(|line| line.split(' ').nth(1));
    places
        .map(|place| PathBuf::from(place).join("Windows/System32/WindowsPowerShell/v1.0/powershell.exe"))
        .find(|file| file.is_file())
}

impl Beyond {
    pub fn open() -> Option<Self> {
        Self::by(&shell()?, ASK)
    }

    fn by(shell: &Path, script: &str) -> Option<Self> {
        let quiet = ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script];
        let mut command = Command::new(shell);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
        let mut child = command.args(quiet).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let (asks, said) = (child.stdin.take()?, child.stdout.take()?);
        let heard = Arc::new(Mutex::new((0, Arc::default())));
        let into = heard.clone();
        std::thread::spawn(move || {
            let mut lines = Vec::new();
            for line in BufReader::new(said).lines().map_while(Result::ok) {
                if line.trim_end() == "end" {
                    let seen = read(lines.iter().map(String::as_str));
                    let seen = Arc::new(Seen { at: Some(Instant::now()), ..seen });
                    let mut heard = into.lock().unwrap();
                    *heard = (heard.0 + 1, seen);
                    lines.clear();
                } else {
                    lines.push(line);
                }
            }
        });
        let mut new = Self { child, asks, asked: Instant::now(), count: 0, heard };
        new.ask();
        Some(new)
    }

    fn ask(&mut self) {
        (self.asked, self.count) = (Instant::now(), self.count + 1);
        // When it has ended, `look` finds that out.
        let _ = self.asks.write_all(b"\n").and_then(|()| self.asks.flush());
    }

    /// The last answer with its number, 0 while there is none; and asks for the next one when it is time. None when the
    /// program has ended.
    pub fn look(&mut self) -> Option<(u64, Arc<Seen>)> {
        if !matches!(self.child.try_wait(), Ok(None)) {
            return None;
        }
        let heard = self.heard.lock().unwrap().clone();
        if heard.0 == self.count && self.asked.elapsed() >= REST {
            self.ask();
        }
        Some(heard)
    }
}

impl Drop for Beyond {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read<'a>(lines: impl Iterator<Item = &'a str>) -> Seen {
    let mut seen = Seen::default();
    let (mut disks, mut engines, mut card) = (Vec::new(), Vec::new(), None);
    for line in lines {
        let parts: Vec<&str> = line.trim_end().split('|').collect();
        let number = |at: usize| parts.get(at).and_then(|text| text.parse::<f64>().ok());
        let whole = &mut seen.whole;
        match (parts[0], number(1), number(2)) {
            ("cpu", Some(busy), _) => whole.cpu = Some(busy),
            ("threads", Some(threads), _) => whole.threads = threads as usize,
            ("memory", Some(all), Some(free)) => whole.memory = Some((((all - free) * 1024.0) as u64, (all * 1024.0) as u64)),
            ("disk", _, Some(idle)) => {
                disks.push((parts[1].to_string(), idle, number(3).unwrap_or(0.0), number(4).unwrap_or(0.0)));
            }
            ("card", Some(used), _) => *card.get_or_insert(0) += used as u64,
            ("engine", _, Some(busy)) => engines.push((parts[1].to_string(), busy)),
            ("program", Some(pid), parent) => {
                let whole = |at: usize| number(at).unwrap_or(0.0) as u64;
                let name = parts.get(6..).unwrap_or_default().join("|");
                let parent = parent.map(|pid| pid as u32);
                seen.programs.insert(pid as u32, Program { parent, started: whole(3), cpu: whole(4), memory: whole(5), name });
            }
            _ => {}
        }
    }
    seen.whole.disks = physical(disks);
    seen.whole.gpu = card.map(|used| gpu(engines, Some(used)));
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_of_windows_is_read() {
        let said = "cpu|37\r\nmemory|1000|400\r\ndisk|0 C:|90|0|0\r\ndisk|1 D: E:|20|1024|2048\r\ndisk|_Total|55|1024|2048\r\ncard|5000\r\nengine|pid_7_luid_0x00000000_0x00000001_phys_0_eng_0_engtype_3D|30\r\nengine|pid_9_luid_0x00000000_0x00000001_phys_0_eng_0_engtype_3D|20\r\nengine|pid_9_luid_0x00000000_0x00000001_phys_0_eng_5_engtype_Copy|40\r\nprogram|7|4|1700000000|1500|4096|ferry.exe\r\nprogram|4|0||0|0|System";
        let seen = read(said.lines());
        assert_eq!((seen.whole.cpu, seen.whole.memory), (Some(37.0), Some((600 * 1024, 1000 * 1024))));
        let disks: Vec<_> = seen.whole.disks.iter().map(|disk| (disk.name.as_str(), disk.busy, disk.written)).collect();
        assert_eq!(disks, [("C:", 10.0, 0.0), ("D: E:", 80.0, 2048.0)]);
        let gpu = seen.whole.gpu.unwrap();
        assert_eq!((gpu.busy, gpu.memory, gpu.by[&9]), (50.0, Some(5000), 40.0));
        assert_eq!(
            seen.programs[&7],
            Program { parent: Some(4), started: 1_700_000_000, cpu: 1500, memory: 4096, name: "ferry.exe".into() }
        );
    }
    /// The program that Windows is asked by runs on Windows itself as well.
    #[test]
    #[cfg(windows)]
    fn windows_answers_what_it_is_asked() {
        // Run the actual script and pipe, with invented answers to the system queries.
        let fixture = r#"
function Get-CimInstance($Query) {
  switch -Wildcard ($Query) {
    '*FROM Win32_Process' {
      [pscustomobject]@{ ProcessId=7; ParentProcessId=4; Name='ferry.exe'; CreationDate=[datetime]'2026-01-01Z'; WorkingSetSize=4096; KernelModeTime=10000; UserModeTime=20000 }
      [pscustomobject]@{ ProcessId=4; ParentProcessId=0; Name='pier.exe' }
    }
    '*FROM Win32_ComputerSystem' { [pscustomobject]@{ NumberOfLogicalProcessors=4 } }
    '*FROM Win32_OperatingSystem' { [pscustomobject]@{ TotalVisibleMemorySize=1000; FreePhysicalMemory=400 } }
    '*PerfOS_Processor*' { [pscustomobject]@{ PercentIdleTime=63 } }
    '*PerfDisk_PhysicalDisk' { [pscustomobject]@{ Name='0 C:'; PercentIdleTime=90 } }
  }
}
"#;
        let mut beyond = Beyond::by(Path::new("powershell.exe"), &format!("{fixture}{ASK}")).unwrap();
        let begin = Instant::now();
        let seen = loop {
            let (count, seen) = beyond.look().expect("it runs on");
            if count > 0 {
                break seen;
            }
            assert!(begin.elapsed() < Duration::from_secs(60), "no answer");
            std::thread::sleep(Duration::from_millis(100));
        };
        assert_eq!(seen.programs.len(), 2);
        let own = &seen.programs[&7];
        assert_eq!((own.name.as_str(), own.memory, own.cpu, own.started), ("ferry.exe", 4096, 3, 1_767_225_600));
        assert_eq!(seen.programs[&own.parent.unwrap()].name, "pier.exe");
        assert_eq!(seen.whole.memory, Some((600 * 1024, 1000 * 1024)));
        assert_eq!((seen.whole.threads, seen.whole.cpu), (4, Some(37.0)));
        assert_eq!(seen.whole.disks[0].busy, 10.0);
    }
}
