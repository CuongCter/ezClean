//! Tự cài đặt ezClean vào máy (không cần quyền Admin):
//! - Chép exe vào %LOCALAPPDATA%\Programs\ezClean
//! - Tạo shortcut ở Start Menu (+ Desktop nếu chọn)
//! - Đăng ký vào Cài đặt › Ứng dụng để gỡ như app bình thường (ezclean.exe --uninstall)

use crate::util::*;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;
use winreg::enums::*;
use winreg::RegKey;

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ezClean";
const EXE_NAME: &str = "ezClean.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn install_dir() -> Option<PathBuf> {
    env_dir("LOCALAPPDATA").map(|p| p.join("Programs").join("ezClean"))
}

pub fn installed_exe() -> Option<PathBuf> {
    install_dir().map(|d| d.join(EXE_NAME))
}

pub fn is_installed() -> bool {
    installed_exe().map(|p| p.is_file()).unwrap_or(false)
}

/// Đang chạy chính bản đã cài?
pub fn running_installed() -> bool {
    match (std::env::current_exe(), installed_exe()) {
        (Ok(cur), Some(inst)) => same_path(&cur, &inst),
        _ => false,
    }
}

/// Cài (hoặc cập nhật) ezClean. Trả về đường dẫn exe đã cài.
pub fn install(desktop_shortcut: bool) -> Result<PathBuf, String> {
    let dir = install_dir().ok_or_else(|| "Không xác định được thư mục cài đặt".to_string())?;
    let target = dir.join(EXE_NAME);
    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục cài đặt: {e}"))?;
    if !same_path(&src, &target) {
        fs::copy(&src, &target).map_err(|e| {
            if e.raw_os_error() == Some(32) {
                "Bản ezClean đã cài đang mở. Hãy đóng nó rồi thử lại.".to_string()
            } else {
                format!("Không sao chép được file: {e}")
            }
        })?;
    }
    create_shortcuts(&target, desktop_shortcut)?;
    register(&dir, &target).map_err(|e| format!("Không ghi được thông tin gỡ cài đặt: {e}"))?;
    Ok(target)
}

pub fn launch(exe: &Path) -> bool {
    Command::new(exe)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .spawn()
        .is_ok()
}

fn create_shortcuts(target: &Path, desktop: bool) -> Result<(), String> {
    let t = ps_quote(&target.display().to_string());
    let w = ps_quote(&target.parent().unwrap_or(Path::new(".")).display().to_string());
    let desk = if desktop {
        "$places += [Environment]::GetFolderPath('Desktop')"
    } else {
        ""
    };
    let script = format!(
        r#"
$sh = New-Object -ComObject WScript.Shell
$places = @([Environment]::GetFolderPath('Programs'))
{desk}
foreach ($p in $places) {{
  $s = $sh.CreateShortcut((Join-Path $p 'ezClean.lnk'))
  $s.TargetPath = {t}
  $s.WorkingDirectory = {w}
  $s.IconLocation = {t} + ',0'
  $s.Description = 'ezClean - Dọn dẹp và tối ưu Windows'
  $s.Save()
}}
"#
    );
    run_powershell(&script)
        .map(|_| ())
        .map_err(|e| format!("Không tạo được shortcut: {e}"))
}

fn remove_shortcuts() {
    let _ = run_powershell(
        r#"
foreach ($p in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
  Remove-Item -LiteralPath (Join-Path $p 'ezClean.lnk') -Force -ErrorAction SilentlyContinue
}
"#,
    );
}

fn register(dir: &Path, exe: &Path) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINSTALL_KEY)?;
    let exe_s = exe.display().to_string();
    k.set_value("DisplayName", &"ezClean")?;
    k.set_value("DisplayVersion", &VERSION)?;
    k.set_value("Publisher", &"ezClean")?;
    k.set_value("DisplayIcon", &format!("{exe_s},0"))?;
    k.set_value("InstallLocation", &dir.display().to_string())?;
    k.set_value("UninstallString", &format!("\"{exe_s}\" --uninstall"))?;
    k.set_value("QuietUninstallString", &format!("\"{exe_s}\" --uninstall --quiet"))?;
    k.set_value("NoModify", &1u32)?;
    k.set_value("NoRepair", &1u32)?;
    let size_kb = fs::metadata(exe).map(|m| m.len() / 1024).unwrap_or(0) as u32;
    k.set_value("EstimatedSize", &size_kb)?;
    if let Some((y, m, d)) = ymd(SystemTime::now()) {
        k.set_value("InstallDate", &format!("{y:04}{m:02}{d:02}"))?;
    }
    Ok(())
}

/// Chạy khi gọi `ezclean.exe --uninstall` (từ Cài đặt › Ứng dụng).
pub fn run_uninstall(quiet: bool) {
    if !quiet
        && !message_box(
            "Gỡ cài đặt ezClean khỏi máy?\n\nShortcut và thư mục cài đặt của ezClean sẽ bị xoá.",
            true,
        )
    {
        return;
    }
    remove_shortcuts();
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY);
    if !quiet {
        message_box("Đã gỡ cài đặt ezClean.", false);
    }
    // exe đang chạy không tự xoá được → nhờ cmd xoá thư mục sau 2 giây.
    if let Some(dir) = install_dir() {
        if dir.is_dir() && dir.ends_with("Programs\\ezClean") {
            let _ = Command::new("cmd.exe")
                .raw_arg(format!(
                    "/c ping 127.0.0.1 -n 3 > nul & rmdir /s /q \"{}\"",
                    dir.display()
                ))
                .current_dir(std::env::temp_dir())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
}

fn message_box(text: &str, yes_no: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO,
    };
    let t = wide(text);
    let c = wide("ezClean");
    let flags = if yes_no { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    let r = unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), flags) };
    r == IDYES
}
