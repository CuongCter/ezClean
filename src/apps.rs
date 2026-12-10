//! Liệt kê ứng dụng đã cài (Win32/MSI + Microsoft Store), gỡ cài đặt, quét phần sót.

use crate::util::*;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use winreg::enums::*;
use winreg::RegKey;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Desktop,
    Store,
}

#[derive(Clone)]
pub struct AppInfo {
    /// Định danh duy nhất: khoá registry hoặc PackageFullName.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size: u64,
    /// yyyymmdd, dùng để sắp xếp.
    pub date_key: String,
    pub location: String,
    pub uninstall_cmd: String,
    pub kind: AppKind,
    pub package: String,
    pub can_uninstall: bool,
}

impl AppInfo {
    pub fn date_text(&self) -> String {
        let d = &self.date_key;
        if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) {
            format!("{}/{}/{}", &d[6..8], &d[4..6], &d[0..4])
        } else {
            "—".into()
        }
    }
}

pub fn list_apps() -> (Vec<AppInfo>, Option<String>) {
    let mut apps = list_desktop();
    let mut warn = None;
    match list_store() {
        Ok(mut s) => apps.append(&mut s),
        Err(e) => warn = Some(format!("Không đọc được ứng dụng Microsoft Store: {e}")),
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    (apps, warn)
}

fn list_desktop() -> Vec<AppInfo> {
    let sources = [
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            "HKLM",
        ),
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            "HKLM32",
        ),
        (
            RegKey::predef(HKEY_CURRENT_USER),
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            "HKCU",
        ),
    ];
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (root, path, label) in sources.iter() {
        let Ok(key) = root.open_subkey_with_flags(path, KEY_READ) else { continue };
        for sub_name in key.enum_keys().flatten() {
            let Ok(sub) = key.open_subkey_with_flags(&sub_name, KEY_READ) else { continue };
            let name: String = sub.get_value("DisplayName").unwrap_or_default();
            let name = name.trim().to_string();
            if name.is_empty() {
                continue;
            }
            if sub.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
                continue;
            }
            if sub.get_value::<String, _>("ParentKeyName").is_ok() {
                continue; // Bản cập nhật của app khác.
            }
            let release: String = sub.get_value("ReleaseType").unwrap_or_default();
            if release.contains("Update") || release.contains("Hotfix") {
                continue;
            }
            let version: String = sub.get_value("DisplayVersion").unwrap_or_default();
            if !seen.insert((name.to_lowercase(), version.clone())) {
                continue;
            }
            let mut uninstall: String = sub.get_value("UninstallString").unwrap_or_default();
            if uninstall.trim().is_empty()
                && sub.get_value::<u32, _>("WindowsInstaller").unwrap_or(0) == 1
                && sub_name.starts_with('{')
            {
                uninstall = format!("MsiExec.exe /X{sub_name}");
            }
            let no_remove = sub.get_value::<u32, _>("NoRemove").unwrap_or(0) == 1;
            let size_kb: u32 = sub.get_value("EstimatedSize").unwrap_or(0);
            let location: String = sub.get_value("InstallLocation").unwrap_or_default();
            let location = location.trim().trim_matches('"').trim_end_matches('\\').to_string();
            let date_key: String = sub.get_value("InstallDate").unwrap_or_default();
            let publisher: String = sub.get_value("Publisher").unwrap_or_default();
            out.push(AppInfo {
                id: format!("{label}\\{sub_name}"),
                name,
                publisher: publisher.trim().to_string(),
                version,
                size: size_kb as u64 * 1024,
                date_key: date_key.trim().to_string(),
                location,
                can_uninstall: !no_remove && !uninstall.trim().is_empty(),
                uninstall_cmd: uninstall,
                kind: AppKind::Desktop,
                package: String::new(),
            });
        }
    }
    // Bổ sung dung lượng cho app không khai báo EstimatedSize.
    for a in out.iter_mut() {
        if a.size == 0 && !a.location.is_empty() {
            let p = Path::new(&a.location);
            if p.is_dir() && normal_components(p) >= 2 {
                a.size = dir_size(p, 200_000);
            }
        }
    }
    out
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "PascalCase")]
struct StorePkg {
    name: String,
    full_name: String,
    version: String,
    location: String,
}

fn list_store() -> Result<Vec<AppInfo>, String> {
    let script = r#"
$r = Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.NonRemovable -and -not $_.IsResourcePackage -and "$($_.SignatureKind)" -ne 'System' } | ForEach-Object {
  [pscustomobject]@{ Name="$($_.Name)"; FullName="$($_.PackageFullName)"; Version="$($_.Version)"; Location="$($_.InstallLocation)" }
}
if (-not $r) { $r = @() }
ConvertTo-Json -InputObject @($r) -Compress
"#;
    let out = run_powershell(script)?;
    let pkgs: Vec<StorePkg> = parse_json_list(&out)?;
    let mut apps = Vec::new();
    for p in pkgs {
        if p.full_name.is_empty() {
            continue;
        }
        let loc = PathBuf::from(&p.location);
        let (disp, publ) = manifest_names(&loc);
        let date_key = fs::metadata(&loc)
            .and_then(|m| m.created())
            .ok()
            .and_then(ymd)
            .map(|(y, m, d)| format!("{y:04}{m:02}{d:02}"))
            .unwrap_or_default();
        apps.push(AppInfo {
            id: p.full_name.clone(),
            name: disp.unwrap_or_else(|| prettify_package(&p.name)),
            publisher: publ.unwrap_or_default(),
            version: p.version,
            size: if loc.is_dir() { dir_size(&loc, 100_000) } else { 0 },
            date_key,
            location: p.location,
            uninstall_cmd: String::new(),
            kind: AppKind::Store,
            package: p.full_name,
            can_uninstall: true,
        });
    }
    Ok(apps)
}

fn manifest_names(loc: &Path) -> (Option<String>, Option<String>) {
    let Ok(xml) = fs::read_to_string(loc.join("AppxManifest.xml")) else {
        return (None, None);
    };
    (xml_tag(&xml, "DisplayName"), xml_tag(&xml, "PublisherDisplayName"))
}

fn xml_tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let s = xml.find(&open)? + open.len();
    let e = xml[s..].find(&format!("</{name}>"))? + s;
    let v = xml[s..e].trim();
    if v.is_empty() || v.starts_with("ms-resource:") {
        None
    } else {
        Some(
            v.replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'"),
        )
    }
}

/// "Microsoft.WindowsCalculator" -> "Windows Calculator"
fn prettify_package(name: &str) -> String {
    let base = name.split_once('.').map(|(_, b)| b).unwrap_or(name);
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in base.chars() {
        if ch == '.' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = ch.is_lowercase();
        out.push(ch);
    }
    out
}

/// Chạy trình gỡ cài đặt chính thức và chờ nó kết thúc.
pub fn uninstall(app: &AppInfo) -> Result<String, String> {
    match app.kind {
        AppKind::Store => {
            run_powershell(&format!(
                "Remove-AppxPackage -Package {}",
                ps_quote(&app.package)
            ))?;
            Ok(format!("Đã gỡ {}", app.name))
        }
        AppKind::Desktop => {
            if app.uninstall_cmd.trim().is_empty() {
                return Err("Ứng dụng này không có trình gỡ cài đặt".into());
            }
            let cmd = expand_env(&app.uninstall_cmd);
            let (exe, mut args) = split_command(&cmd);
            let exe_lower = exe.to_lowercase();
            if exe_lower.ends_with("msiexec.exe") || exe_lower == "msiexec" {
                // Đảm bảo dùng /X (gỡ) thay vì /I (sửa/cài).
                if let Some(g) = extract_guid(&args) {
                    args = format!("/X{g}");
                }
            }
            let code = shell_execute_wait(&exe, &args)?;
            Ok(format!("Trình gỡ của {} đã đóng (mã thoát {code})", app.name))
        }
    }
}

fn extract_guid(s: &str) -> Option<String> {
    let start = s.find('{')?;
    let end = s[start..].find('}')? + start;
    Some(s[start..=end].to_string())
}

// ----------------------------------------------------------------------------
// Quét phần sót lại sau khi gỡ
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct Leftover {
    pub path: PathBuf,
    pub size: u64,
    pub selected: bool,
}

const DENY_NAMES: &[&str] = &[
    "microsoft", "windows", "common files", "windowsapps", "packages", "temp", "programs",
    "microsoft shared", "internet explorer", "windows defender", "windows nt", "system32",
    "users", "program files", "program files (x86)", "programdata", "appdata", "local",
    "roaming", "locallow", "desktop", "documents", "downloads", "microsoft.net", "nvidia",
    "nvidia corporation", "intel", "amd", "package cache", "installer",
];

fn leftover_bases() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA"] {
        if let Some(p) = env_dir(var) {
            v.push(p);
        }
    }
    if let Some(l) = env_dir("LOCALAPPDATA") {
        v.push(l.join("Programs"));
        if let Some(parent) = l.parent() {
            v.push(parent.join("LocalLow"));
        }
    }
    let mut seen = HashSet::new();
    v.retain(|p| seen.insert(norm(p)));
    v
}

fn clean_app_name(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for ch in s.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let words: Vec<&str> = out
        .split_whitespace()
        .filter(|w| {
            let wl = w.to_lowercase();
            let version_like = w.chars().any(|c| c.is_ascii_digit())
                && w.chars().all(|c| c.is_ascii_digit() || ".-_vV".contains(c));
            !version_like && !["x64", "x86", "64-bit", "32-bit", "-", "–"].contains(&wl.as_str())
        })
        .collect();
    words
        .join(" ")
        .trim_matches(|c: char| c == '-' || c == ' ' || c == ',')
        .to_string()
}

fn clean_publisher(s: &str) -> String {
    let mut p = s.trim().to_string();
    for suf in [
        ", Inc.", " Inc.", ", Inc", " Inc", " Corporation", " Corp.", " Co., Ltd.", " Co.,Ltd.",
        " Ltd.", " Ltd", " LLC", " GmbH", " S.A.", " B.V.", " Limited", " AG",
    ] {
        if p.ends_with(suf) {
            p.truncate(p.len() - suf.len());
        }
    }
    p.trim_end_matches(['.', ',']).trim().to_string()
}

fn is_safe_leftover(path: &Path, bases: &[PathBuf]) -> bool {
    let win = windows_dir();
    if same_path(path, &win) || is_under(path, &win) {
        return false;
    }
    let Some(last) = path.file_name() else { return false };
    let last = last.to_string_lossy().to_lowercase();
    if last.len() < 3 || DENY_NAMES.contains(&last.as_str()) {
        return false;
    }
    if bases.iter().any(|b| same_path(b, path)) {
        return false;
    }
    if bases.iter().any(|b| is_under(path, b)) {
        return true;
    }
    // Thư mục cài đặt tuỳ chọn (vd: D:\Games\App) – phải đủ sâu và không nằm trong Users.
    let users = Path::new(r"C:\Users");
    normal_components(path) >= 2 && !is_under(path, users) && !same_path(path, users)
}

/// Tìm thư mục còn sót của app vừa gỡ. `others` là InstallLocation của các app còn lại.
pub fn find_leftovers(app: &AppInfo, others: &[String]) -> Vec<Leftover> {
    let bases = leftover_bases();
    let mut cands: Vec<PathBuf> = Vec::new();

    if !app.location.is_empty() {
        cands.push(PathBuf::from(&app.location));
    }

    if app.kind == AppKind::Store {
        // Dữ liệu của app Store nằm ở %LOCALAPPDATA%\Packages\<PackageFamilyName>
        let parts: Vec<&str> = app.package.split('_').collect();
        if parts.len() >= 2 {
            if let Some(local) = env_dir("LOCALAPPDATA") {
                let family = format!("{}_{}", parts[0], parts[parts.len() - 1]);
                cands.push(local.join("Packages").join(family));
            }
        }
    } else {
        let name = clean_app_name(&app.name);
        let publisher = clean_publisher(&app.publisher);
        let mut names: Vec<String> = vec![name.clone(), name.replace(' ', "")];
        let mut pub_names = names.clone();
        if !publisher.is_empty() {
            let prefix = format!("{} ", publisher.to_lowercase());
            if name.to_lowercase().starts_with(&prefix) {
                pub_names.push(name[prefix.len()..].trim().to_string());
            }
        }
        names.retain(|n| n.chars().count() >= 3);
        pub_names.retain(|n| n.chars().count() >= 2);
        for base in &bases {
            for n in &names {
                cands.push(base.join(n));
            }
            if publisher.chars().count() >= 2 {
                for n in &pub_names {
                    cands.push(base.join(&publisher).join(n));
                }
            }
        }
    }

    let other_paths: Vec<PathBuf> = others
        .iter()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for c in cands {
        if !seen.insert(norm(&c)) {
            continue;
        }
        let Ok(md) = fs::symlink_metadata(&c) else { continue };
        if !md.is_dir() || is_reparse(&md) || !is_safe_leftover(&c, &bases) {
            continue;
        }
        // Không xoá thư mục mà app khác vẫn đang dùng.
        if other_paths
            .iter()
            .any(|o| same_path(o, &c) || is_under(o, &c) || is_under(&c, o))
        {
            continue;
        }
        out.push(Leftover {
            size: dir_size(&c, 300_000),
            path: c,
            selected: true,
        });
    }
    out
}

/// Xoá các thư mục sót. Trả về (số thư mục đã xoá, dung lượng giải phóng, số lỗi).
pub fn delete_leftovers(items: Vec<Leftover>) -> (usize, u64, usize) {
    let bases = leftover_bases();
    let (mut ok, mut freed, mut fail) = (0, 0, 0);
    for it in items {
        if !is_safe_leftover(&it.path, &bases) {
            fail += 1;
            continue;
        }
        let mut res = fs::remove_dir_all(&it.path);
        if res.is_err() {
            clear_readonly(&it.path);
            res = fs::remove_dir_all(&it.path);
        }
        match res {
            Ok(()) => {
                ok += 1;
                freed += it.size;
            }
            Err(_) => fail += 1,
        }
    }
    (ok, freed, fail)
}

fn clear_readonly(dir: &Path) {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(md) = fs::symlink_metadata(&p) else { continue };
            if is_reparse(&md) {
                continue;
            }
            if md.is_dir() {
                stack.push(p);
            } else {
                let mut perm = md.permissions();
                if perm.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perm.set_readonly(false);
                    let _ = fs::set_permissions(&p, perm);
                }
            }
        }
    }
}
