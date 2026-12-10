//! Ứng dụng khởi động cùng Windows: Registry Run + thư mục Startup.
//! Bật/tắt giống hệt Task Manager (qua khoá StartupApproved), nên luôn hoàn tác được.

use crate::util::*;
use std::fs;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_WOW: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(Clone)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub location: &'static str,
    pub enabled: bool,
    /// true = HKLM / thư mục Startup chung (cần quyền Admin để đổi).
    pub machine: bool,
    approved_sub: &'static str,
    approved_name: String,
    pub target: Option<PathBuf>,
}

pub fn list_startup() -> Vec<StartupItem> {
    let mut v = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    read_run(&hkcu, RUN, false, "Run", "Registry (người dùng)", &mut v);
    read_run(&hklm, RUN, true, "Run", "Registry (toàn máy)", &mut v);
    read_run(&hklm, RUN_WOW, true, "Run32", "Registry (toàn máy, 32-bit)", &mut v);

    if let Some(appdata) = env_dir("APPDATA") {
        read_folder(
            appdata.join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            false,
            "Thư mục Startup (người dùng)",
            &hkcu,
            &mut v,
        );
    }
    if let Some(pd) = env_dir("ProgramData") {
        read_folder(
            pd.join(r"Microsoft\Windows\Start Menu\Programs\StartUp"),
            true,
            "Thư mục Startup (toàn máy)",
            &hklm,
            &mut v,
        );
    }
    v.sort_by_key(|i| i.name.to_lowercase());
    v
}

fn is_enabled(root: &RegKey, sub: &str, name: &str) -> bool {
    root.open_subkey(format!("{APPROVED}\\{sub}"))
        .and_then(|k| k.get_raw_value(name))
        .map(|v| v.bytes.first().map(|b| b & 1 == 0).unwrap_or(true))
        .unwrap_or(true)
}

fn read_run(
    root: &RegKey,
    path: &str,
    machine: bool,
    sub: &'static str,
    label: &'static str,
    out: &mut Vec<StartupItem>,
) {
    let Ok(k) = root.open_subkey_with_flags(path, KEY_READ) else { return };
    for (name, _) in k.enum_values().flatten() {
        if name.is_empty() {
            continue;
        }
        let Ok(cmd) = k.get_value::<String, _>(&name) else { continue };
        let (exe, _) = split_command(&expand_env(&cmd));
        out.push(StartupItem {
            enabled: is_enabled(root, sub, &name),
            name: name.clone(),
            command: cmd,
            location: label,
            machine,
            approved_sub: sub,
            approved_name: name,
            target: Some(PathBuf::from(exe)),
        });
    }
}

fn read_folder(
    dir: PathBuf,
    machine: bool,
    label: &'static str,
    root: &RegKey,
    out: &mut Vec<StartupItem>,
) {
    let Ok(rd) = fs::read_dir(&dir) else { return };
    for e in rd.flatten() {
        let fname = e.file_name().to_string_lossy().to_string();
        if fname.eq_ignore_ascii_case("desktop.ini") || !e.path().is_file() {
            continue;
        }
        let display = e
            .path()
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| fname.clone());
        out.push(StartupItem {
            enabled: is_enabled(root, "StartupFolder", &fname),
            name: display,
            command: e.path().display().to_string(),
            location: label,
            machine,
            approved_sub: "StartupFolder",
            approved_name: fname,
            target: Some(e.path()),
        });
    }
}

pub fn set_enabled(item: &StartupItem, enabled: bool) -> Result<String, String> {
    let root = RegKey::predef(if item.machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    });
    let (k, _) = root
        .create_subkey(format!("{APPROVED}\\{}", item.approved_sub))
        .map_err(map_err)?;
    let mut bytes = vec![0u8; 12];
    if enabled {
        bytes[0] = 0x02;
    } else {
        bytes[0] = 0x03;
        bytes[4..12].copy_from_slice(&filetime_now_bytes());
    }
    k.set_raw_value(
        &item.approved_name,
        &RegValue {
            bytes,
            vtype: REG_BINARY,
        },
    )
    .map_err(map_err)?;
    Ok(format!(
        "Đã {} khởi động cùng Windows: {}",
        if enabled { "bật" } else { "tắt" },
        item.name
    ))
}

fn map_err(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        "Cần chạy ezClean với quyền Admin để thay đổi mục này".into()
    } else {
        format!("Lỗi registry: {e}")
    }
}
