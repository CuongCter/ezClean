//! Đọc thông tin hệ thống bằng Win32 API: RAM, ổ đĩa, danh sách tiến trình.

use crate::util::wide;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

/// (tổng RAM, RAM đang dùng) tính bằng byte.
pub fn memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut st: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    st.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut st) } == 0 {
        return (0, 0);
    }
    (st.ullTotalPhys, st.ullTotalPhys.saturating_sub(st.ullAvailPhys))
}

pub struct DiskInfo {
    pub mount: String,
    pub total: u64,
    pub avail: u64,
}

/// Các ổ đĩa cố định (ổ cứng/SSD).
pub fn disks() -> Vec<DiskInfo> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW,
    };
    const DRIVE_FIXED: u32 = 3;
    let mut buf = vec![0u16; 512];
    let n = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    let mut out = Vec::new();
    for root in String::from_utf16_lossy(&buf[..n.min(buf.len())]).split('\0') {
        if root.is_empty() {
            continue;
        }
        let w = wide(root);
        if unsafe { GetDriveTypeW(w.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) } != 0 && total > 0 {
            out.push(DiskInfo {
                mount: root.trim_end_matches('\\').to_string(),
                total,
                avail,
            });
        }
    }
    out
}

pub struct RawProc {
    pub pid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
    pub memory: u64,
    /// % CPU trên toàn bộ các nhân (0–100).
    pub cpu: f32,
}

/// Lưu thời gian CPU lần đo trước để tính % CPU.
#[derive(Default)]
pub struct CpuTracker {
    prev: HashMap<u32, u64>,
    prev_at: Option<Instant>,
}

impl CpuTracker {
    pub fn snapshot(&mut self) -> Vec<RawProc> {
        use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows_sys::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };

        let now = Instant::now();
        let elapsed_100ns = self
            .prev_at
            .map(|t| now.duration_since(t).as_nanos() as f64 / 100.0)
            .unwrap_or(0.0);
        let ncpu = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
        let mut next: HashMap<u32, u64> = HashMap::new();
        let mut out = Vec::new();

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return out;
            }
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut pe) != 0;
            while ok {
                let pid = pe.th32ProcessID;
                let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                let mut p = RawProc { pid, name, exe: None, memory: 0, cpu: 0.0 };

                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut size = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size) != 0 {
                        p.exe = Some(PathBuf::from(String::from_utf16_lossy(&buf[..size as usize])));
                    }
                    let mut mc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
                    mc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                    if K32GetProcessMemoryInfo(h, &mut mc, mc.cb) != 0 {
                        p.memory = mc.WorkingSetSize as u64;
                    }
                    let mut t: [FILETIME; 4] = std::mem::zeroed();
                    if GetProcessTimes(h, &mut t[0], &mut t[1], &mut t[2], &mut t[3]) != 0 {
                        let ft = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
                        let total = ft(&t[2]) + ft(&t[3]);
                        if let Some(prev) = self.prev.get(&pid) {
                            if elapsed_100ns > 0.0 && total >= *prev {
                                p.cpu = ((total - prev) as f64 / elapsed_100ns / ncpu * 100.0) as f32;
                            }
                        }
                        next.insert(pid, total);
                    }
                    CloseHandle(h);
                }
                out.push(p);
                ok = Process32NextW(snap, &mut pe) != 0;
            }
            CloseHandle(snap);
        }
        self.prev = next;
        self.prev_at = Some(now);
        out
    }
}
