# With working folders on stdin, answers only which repositories they belong to. Otherwise prints one JSON with the
# programs that run, who holds the conversations of Codex and Antigravity open, and what the machine does.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

# As in scan::root_of, a missing folder may still have a repository above it.
function Repository([string]$folder) {
  if ($folder -notmatch '^(\\\\\?\\)?[a-z]:[\\/]') { return }
  try {
    for ($dir = [IO.DirectoryInfo]::new($folder); $dir; $dir = $dir.Parent) {
      $git = [IO.Path]::Combine($dir.FullName, '.git')
      if ([IO.Directory]::Exists($git)) { return $dir.FullName }
      if ([IO.File]::Exists($git)) {
        try { $link = [IO.File]::ReadAllText($git, [Text.UTF8Encoding]::new($false, $true)).Trim() }
        catch { continue }
        if ($link -cmatch '^gitdir:\s*(.+)$') {
          $to = [IO.Path]::Combine($dir.FullName, $Matches[1])
          for ($p = [IO.DirectoryInfo]::new($to); $p; $p = $p.Parent) {
            if ($p.Name -ceq '.git' -and $p.Parent) { return $p.Parent.FullName }
          }
        }
        return $dir.FullName
      }
    }
  } catch { return }
}

$folders = [IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.Encoding]::UTF8).ReadToEnd()
if ($folders.Length) {
  $out = [Console]::OpenStandardOutput()
  foreach ($folder in $folders.TrimEnd([char]0).Split([char]0)) {
    $bytes = [Text.Encoding]::UTF8.GetBytes([string](Repository $folder) + [char]0)
    $out.Write($bytes, 0, $bytes.Length)
  }
  $out.Flush()
  exit
}

function Ask($what) { Get-CimInstance -Query $what -ErrorAction SilentlyContinue }

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
public static class Files {
  [StructLayout(LayoutKind.Sequential, Pack = 4)] struct Unique { public int Id; public long Started; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Info {
    public Unique Process;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Name;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Service;
    public int Type; public uint Status; public uint Session; public int Restartable;
  }
  [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)] static extern int RmStartSession(out uint session, int flags, StringBuilder key);
  [DllImport("rstrtmgr.dll")] static extern int RmEndSession(uint session);
  [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)] static extern int RmRegisterResources(uint session, uint files, string[] names, uint programs, IntPtr of, uint services, IntPtr called);
  [DllImport("rstrtmgr.dll")] static extern int RmGetList(uint session, out uint needed, ref uint count, [In, Out] Info[] all, ref uint reasons);

  // Windows' own Restart Manager tells it. A file that nobody holds takes it a tenth of the time of one that is held, so
  // each is asked for by itself.
  public static int[] Holders(string file) {
    uint session;
    var found = new List<int>();
    if (RmStartSession(out session, 0, new StringBuilder(33)) != 0) throw new Exception("the Restart Manager does not begin");
    try {
      uint needed = 8, count = 0, reasons = 0;
      int answer = RmRegisterResources(session, 1, new[] { file }, 0, IntPtr.Zero, 0, IntPtr.Zero);
      Info[] all = null;
      // When more have it than there is room for, it says how many.
      if (answer == 0) do { all = new Info[count = needed]; answer = RmGetList(session, out needed, ref count, all, ref reasons); } while (answer == 234);
      if (answer != 0 && File.Exists(file)) throw new Exception("the Restart Manager says " + answer);
      if (answer == 0) for (int n = 0; n < count; n++) found.Add(all[n].Process.Id);
    } finally { RmEndSession(session); }
    return found.ToArray();
  }
}

public static class Marks {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(int rights, bool inherit, int id);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr process);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr process, IntPtr from, byte[] into, IntPtr size, IntPtr read);
  [DllImport("ntdll.dll")] static extern int NtQueryInformationProcess(IntPtr process, int what, long[] into, int size, IntPtr said);

  // The marks by which an app tells the programs it starts which conversation started them. They stand in the environment
  // of a program, of which nothing else is taken. Those of other users and of Windows itself are closed to us.
  static readonly string[] Names = { "CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID", "ANTIGRAVITY_CONVERSATION_ID" };
  public static Dictionary<string, string> Of(int id) {
    var found = new Dictionary<string, string>();
    var process = OpenProcess(0x1010, false, id);
    if (process == IntPtr.Zero) return found;
    try {
      var about = new long[6];
      var place = new byte[8];
      Func<long, long> at = from => ReadProcessMemory(process, new IntPtr(from), place, new IntPtr(8), IntPtr.Zero) ? BitConverter.ToInt64(place, 0) : 0;
      if (NtQueryInformationProcess(process, 0, about, 48, IntPtr.Zero) != 0 || about[1] == 0) return found;
      long given = at(about[1] + 0x20);
      if (given == 0) return found;
      long from_ = at(given + 0x80), size = at(given + 0x3f0);
      if (from_ == 0 || size <= 0 || size > 1 << 20) return found;
      var all = new byte[size];
      if (!ReadProcessMemory(process, new IntPtr(from_), all, new IntPtr(size), IntPtr.Zero)) return found;
      foreach (var line in Encoding.Unicode.GetString(all).Split('\0'))
        foreach (var name in Names)
          if (line.StartsWith(name + "=", StringComparison.OrdinalIgnoreCase)) found[name] = line.Substring(name.Length + 1);
    } finally { CloseHandle(process); }
    return found;
  }
}
'@

$zero = [DateTime]'1970-01-01'
$at = [long]([DateTime]::UtcNow - $zero).TotalMilliseconds
$programs = @(foreach ($p in Get-CimInstance -Query 'SELECT ProcessId, ParentProcessId, CreationDate, KernelModeTime, UserModeTime, WorkingSetSize, Name FROM Win32_Process') {
  $one = [ordered]@{
    id = $p.ProcessId; parent = $p.ParentProcessId
    started = $(if ($p.CreationDate) { [long][Math]::Floor(($p.CreationDate.ToUniversalTime() - $zero).TotalSeconds) } else { 0 })
    command = $p.Name; cpu = [long](($p.KernelModeTime + $p.UserModeTime) / 10000); memory = $p.WorkingSetSize
  }
  $marks = [Marks]::Of($p.ProcessId)
  if ($marks.Count) { $one.marks = $marks }
  $one
})

function Folders($home_, $folder) {
  Get-ChildItem -Path "$env:USERPROFILE\$home_" -Directory -Force -ErrorAction SilentlyContinue |
    ForEach-Object { Join-Path $_.FullName $folder } | Where-Object { [IO.Directory]::Exists($_) }
}
$since = [DateTime]::UtcNow.AddDays(-3)
$files = @(foreach ($folder in Folders '.codex*' '') {
  # Codex has a lock for each conversation it writes, and takes it away with the end.
  if ([IO.Directory]::Exists("$folder\thread-writer-locks")) {
    [IO.Directory]::EnumerateFiles("$folder\thread-writer-locks", '*-*.lock')
  } elseif ([IO.Directory]::Exists("$folder\sessions")) {
    # Before the summer of 2026 there was only the conversation itself. The time in a folder's list is late for a file that
    # is open, so each file is asked for its own.
    [IO.Directory]::EnumerateFiles("$folder\sessions", '*.jsonl', 'AllDirectories') |
      ForEach-Object { [pscustomobject]@{ file = $_; at = [IO.File]::GetLastWriteTimeUtc($_) } } | Where-Object { $_.at -gt $since } |
      Sort-Object at -Descending | Select-Object -First 40 | ForEach-Object { $_.file }
  }
})
# A database of Antigravity that a program has open has its log beside it.
$files += @(Folders '.gemini\antigravity*' 'conversations' | ForEach-Object { [IO.Directory]::EnumerateFiles($_, '*.db-wal') } |
  ForEach-Object { $_.Substring(0, $_.Length - 4) })
$open = @(foreach ($file in $files) {
  foreach ($id in [Files]::Holders($file)) { [ordered]@{ file = [IO.Path]::GetFileName($file); id = $id } }
})

$processor = Ask 'SELECT PercentIdleTime FROM Win32_PerfFormattedData_PerfOS_Processor WHERE Name="_Total"'
$memory = Ask 'SELECT TotalVisibleMemorySize, FreePhysicalMemory FROM Win32_OperatingSystem'
$machine = [ordered]@{
  threads = (Ask 'SELECT NumberOfLogicalProcessors FROM Win32_ComputerSystem').NumberOfLogicalProcessors
  busy = $(if ($processor) { 100 - $processor.PercentIdleTime })
  memory = $(if ($memory) { ($memory.TotalVisibleMemorySize - $memory.FreePhysicalMemory) * 1024; $memory.TotalVisibleMemorySize * 1024 })
  disks = @(Ask 'SELECT Name, PercentIdleTime, DiskReadBytesPersec, DiskWriteBytesPersec FROM Win32_PerfFormattedData_PerfDisk_PhysicalDisk' |
    ForEach-Object { [ordered]@{ name = $_.Name; idle = $_.PercentIdleTime; read = $_.DiskReadBytesPersec; written = $_.DiskWriteBytesPersec } })
  cards = @(Ask 'SELECT DedicatedUsage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory' | ForEach-Object { $_.DedicatedUsage })
  engines = @(Ask 'SELECT Name, UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine WHERE UtilizationPercentage > 0' |
    ForEach-Object { [ordered]@{ name = $_.Name; busy = $_.UtilizationPercentage } })
}

$said = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json -Compress -Depth 4 ([ordered]@{ at = $at; programs = $programs; open = $open; machine = $machine })))
$out = [Console]::OpenStandardOutput()
$out.Write($said, 0, $said.Length)
$out.Flush()
