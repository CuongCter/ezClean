//! Tiến trình đang chạy, gộp theo tên; phát hiện tiến trình chạy ngầm (không có cửa sổ).

use crate::util::*;
use std::collections::{HashMap, HashSet};
use crate::sysmon::CpuTracker;
use std::path::PathBuf;

#[derive(Clone)]
pub struct ProcGroup {
    pub name: String,
    pub pids: Vec<u32>,
    pub memory: u64,
    pub cpu: f32,
    pub has_window: bool,
    pub exe: Option<PathBuf>,
    /// Tiến trình quan trọng của Windows – không cho kết thúc.
    pub critical: bool,
    /// Thuộc thư mục Windows hoặc không đọc được đường dẫn.
    pub system: bool,
}

impl ProcGroup {
    pub fn is_background(&self) -> bool {
        !self.has_window && !self.critical && !self.system
    }
}

const CRITICAL: &[&str] = &[
    "system", "registry", "system idle process", "idle", "smss.exe", "csrss.exe", "wininit.exe",
    "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe", "dwm.exe",
    "fontdrvhost.exe", "memory compression", "secure system", "sihost.exe", "explorer.exe",
    "ctfmon.exe", "spoolsv.exe", "audiodg.exe", "wudfhost.exe", "conhost.exe",
    "runtimebroker.exe", "searchhost.exe", "startmenuexperiencehost.exe", "textinputhost.exe",
    "shellexperiencehost.exe", "msmpeng.exe", "securityhealthservice.exe", "ezclean.exe",
];

pub fn snapshot(tracker: &mut CpuTracker) -> Vec<ProcGroup> {
    let raw = tracker.snapshot();
    let windowed = windowed_pids();
    let win = windows_dir();
    let mut map: HashMap<String, ProcGroup> = HashMap::new();
    for p in raw {
        let pid = p.pid;
        if pid == 0 {
            continue;
        }
        let name = p.name.clone();
        let key = name.to_lowercase();
        let g = map.entry(key.clone()).or_insert_with(|| ProcGroup {
            name: name.clone(),
            pids: Vec::new(),
            memory: 0,
            cpu: 0.0,
            has_window: false,
            exe: None,
            critical: CRITICAL.contains(&key.as_str()),
            system: false,
        });
        g.pids.push(pid);
        g.memory += p.memory;
        g.cpu += p.cpu;
        if windowed.contains(&pid) {
            g.has_window = true;
        }
        if g.exe.is_none() {
            g.exe = p.exe.filter(|e| !e.as_os_str().is_empty());
        }
    }
    let mut v: Vec<ProcGroup> = map
        .into_values()
        .map(|mut g| {
            g.system = match &g.exe {
                Some(e) => is_under(e, &win),
                None => true,
            };
            g
        })
        .collect();
    v.sort_by(|a, b| b.memory.cmp(&a.memory));
    v
}

/// PID của các tiến trình có cửa sổ hiển thị trên màn hình.
fn windowed_pids() -> HashSet<u32> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
        GW_OWNER,
    };

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let set = &mut *(lparam as *mut HashSet<u32>);
        if IsWindowVisible(hwnd) != 0
            && GetWindow(hwnd, GW_OWNER).is_null()
            && GetWindowTextLengthW(hwnd) > 0
        {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            set.insert(pid);
        }
        1
    }

    let mut set: HashSet<u32> = HashSet::new();
    unsafe {
        EnumWindows(Some(cb), &mut set as *mut _ as LPARAM);
    }
    set
}

pub fn kill_pids(pids: &[u32]) -> Result<String, String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let (mut ok, mut fail) = (0, 0);
    for &pid in pids {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                fail += 1;
                continue;
            }
            if TerminateProcess(h, 1) != 0 {
                ok += 1;
            } else {
                fail += 1;
            }
            CloseHandle(h);
        }
    }
    if ok == 0 && fail > 0 {
        Err("Không kết thúc được tiến trình (có thể cần quyền Admin)".into())
    } else if fail > 0 {
        Ok(format!("Đã kết thúc {ok} tiến trình, {fail} tiến trình không thể kết thúc"))
    } else {
        Ok(format!("Đã kết thúc {ok} tiến trình"))
    }
}
