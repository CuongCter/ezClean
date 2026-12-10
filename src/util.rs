//! Các hàm tiện ích dùng chung: định dạng, PowerShell, quyền Admin, đường dẫn...

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

pub fn fmt_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

pub fn windows_dir() -> PathBuf {
    env_dir("SystemRoot")
        .or_else(|| env_dir("windir"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/// Mở rộng biến môi trường dạng %VAR% trong chuỗi.
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let var = &after[..end];
            match std::env::var(var) {
                Ok(v) if !var.is_empty() => out.push_str(&v),
                _ => {
                    out.push('%');
                    out.push_str(var);
                    out.push('%');
                }
            }
            rest = &after[end + 1..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// Tách một dòng lệnh thành (đường dẫn exe, tham số).
pub fn split_command(cmd: &str) -> (String, String) {
    let c = cmd.trim();
    if let Some(stripped) = c.strip_prefix('"') {
        if let Some(end) = stripped.find('"') {
            return (
                stripped[..end].to_string(),
                stripped[end + 1..].trim().to_string(),
            );
        }
        return (stripped.to_string(), String::new());
    }
    let lower = c.to_lowercase();
    if let Some(i) = lower.find(".exe") {
        let end = i + 4;
        return (c[..end].to_string(), c[end..].trim().to_string());
    }
    match c.find(' ') {
        Some(i) => (c[..i].to_string(), c[i + 1..].trim().to_string()),
        None => (c.to_string(), String::new()),
    }
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18 & 63) as usize] as char);
        out.push(T[(n >> 12 & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Chạy một đoạn script PowerShell ẩn, trả về stdout (UTF-8).
pub fn run_powershell(script: &str) -> Result<String, String> {
    let full = format!(
        "$ProgressPreference='SilentlyContinue';$ErrorActionPreference='Stop';\
         [Console]::OutputEncoding=[System.Text.Encoding]::UTF8;\
         try {{ {script} }} catch {{ [Console]::Out.Write('EZERR:' + $_.Exception.Message); exit 1 }}"
    );
    let utf16: Vec<u8> = full.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let out = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
        ])
        .arg(base64_encode(&utf16))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Không chạy được PowerShell: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout)
        .trim_start_matches('\u{feff}')
        .trim()
        .to_string();
    if let Some(idx) = stdout.find("EZERR:") {
        return Err(stdout[idx + 6..].trim().to_string());
    }
    if !out.status.success() {
        return Err(format!("PowerShell lỗi (mã {:?})", out.status.code()));
    }
    Ok(stdout)
}

/// Đặt chuỗi trong nháy đơn của PowerShell một cách an toàn.
pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Parse JSON từ ConvertTo-Json: chấp nhận mảng, một object đơn lẻ, hoặc rỗng.
pub fn parse_json_list<T: serde::de::DeserializeOwned>(s: &str) -> Result<Vec<T>, String> {
    let s = s.trim();
    if s.is_empty() || s == "null" {
        return Ok(Vec::new());
    }
    if let Ok(v) = serde_json::from_str::<Vec<Option<T>>>(s) {
        return Ok(v.into_iter().flatten().collect());
    }
    serde_json::from_str::<T>(s)
        .map(|x| vec![x])
        .map_err(|e| format!("Dữ liệu trả về không hợp lệ: {e}"))
}

pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// Khởi động lại ezClean với quyền Admin (hiện hộp thoại UAC).
pub fn relaunch_as_admin() -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    (r as isize) > 32
}

/// Chạy chương trình qua ShellExecuteEx (tự hiện UAC nếu cần) và chờ nó kết thúc.
pub fn shell_execute_wait(file: &str, params: &str) -> Result<u32, String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = wide("open");
    let f = wide(file);
    let p = wide(params);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = f.as_ptr();
    info.lpParameters = if params.is_empty() { std::ptr::null() } else { p.as_ptr() };
    info.nShow = SW_SHOWNORMAL;
    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        return Err(format!(
            "Không khởi chạy được trình gỡ: {}",
            std::io::Error::last_os_error()
        ));
    }
    if info.hProcess.is_null() {
        return Ok(0);
    }
    let mut code = 0u32;
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
    }
    Ok(code)
}

/// Mở File Explorer tại đường dẫn (chọn sẵn file nếu là file).
pub fn reveal(path: &Path) {
    let _ = if path.is_file() {
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
    } else if path.is_dir() {
        Command::new("explorer.exe").arg(path).spawn()
    } else if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
        Command::new("explorer.exe").arg(parent).spawn()
    } else {
        return;
    };
}

pub fn norm(p: &Path) -> String {
    let mut s = p.to_string_lossy().to_lowercase().replace('/', "\\");
    while s.ends_with('\\') && s.len() > 3 {
        s.pop();
    }
    s
}

/// `path` nằm hẳn bên trong `root` (không tính chính `root`).
pub fn is_under(path: &Path, root: &Path) -> bool {
    let p = norm(path);
    let mut r = norm(root);
    if !r.ends_with('\\') {
        r.push('\\');
    }
    p.starts_with(&r) && p.len() > r.len()
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

pub fn normal_components(p: &Path) -> usize {
    p.components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count()
}

pub fn is_reparse(md: &fs::Metadata) -> bool {
    md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// Tổng dung lượng thư mục (không đi theo symlink/junction), giới hạn số mục duyệt.
pub fn dir_size(path: &Path, max_entries: usize) -> u64 {
    let mut total = 0u64;
    let mut count = 0usize;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            count += 1;
            if count > max_entries {
                return total;
            }
            let Ok(md) = fs::symlink_metadata(e.path()) else { continue };
            if is_reparse(&md) {
                continue;
            }
            if md.is_dir() {
                stack.push(e.path());
            } else {
                total += md.len();
            }
        }
    }
    total
}

/// FILETIME hiện tại (8 byte little-endian), dùng cho khoá StartupApproved.
pub fn filetime_now_bytes() -> [u8; 8] {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let ft = d.as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    ft.to_le_bytes()
}

/// Chuyển SystemTime sang (năm, tháng, ngày) theo UTC.
pub fn ymd(t: SystemTime) -> Option<(i64, u32, u32)> {
    let secs = t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let z = secs / 86_400 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    Some((y, m, d))
}

/// Gỡ thuộc tính chỉ-đọc rồi xoá file.
pub fn remove_file_force(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let md = fs::metadata(path)?;
            let mut perm = md.permissions();
            if perm.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                fs::set_permissions(path, perm)?;
                fs::remove_file(path)
            } else {
                Err(e)
            }
        }
        Err(e) => Err(e),
    }
}
