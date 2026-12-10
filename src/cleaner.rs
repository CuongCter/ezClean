//! Quét và dọn: Temp, Windows Temp, Prefetch, cache trình duyệt, Thùng rác.
//!
//! Nguyên tắc an toàn:
//! - Không bao giờ đi theo symlink/junction (reparse point).
//! - Chỉ xoá file nằm bên trong thư mục gốc của hạng mục.
//! - Temp: giữ lại file mới hơn 24 giờ (có thể app đang dùng).
//! - File bị khoá / không có quyền thì bỏ qua, không cố ép.
//! - Cache trình duyệt: chỉ thư mục Cache, không động tới cookie/mật khẩu/lịch sử.

use crate::util::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CatKind {
    Files,
    RecycleBin,
}

#[derive(Clone)]
pub struct CleanItem {
    pub path: PathBuf,
    pub size: u64,
    pub selected: bool,
}

#[derive(Clone)]
pub struct Category {
    pub icon: &'static str,
    pub name: String,
    pub desc: String,
    pub kind: CatKind,
    pub roots: Vec<PathBuf>,
    pub recursive: bool,
    pub ext: Option<&'static str>,
    pub min_age_hours: u64,
    pub needs_admin: bool,
    /// Tên tiến trình trình duyệt, để cảnh báo khi đang mở.
    pub process: Option<&'static str>,
    pub selected: bool,
    pub scanned: bool,
    pub items: Vec<CleanItem>,
    pub recycle_size: u64,
    pub recycle_count: u64,
    pub denied: usize,
}

impl Category {
    fn new(icon: &'static str, name: &str, desc: &str, roots: Vec<PathBuf>) -> Self {
        Category {
            icon,
            name: name.to_string(),
            desc: desc.to_string(),
            kind: CatKind::Files,
            roots,
            recursive: true,
            ext: None,
            min_age_hours: 0,
            needs_admin: false,
            process: None,
            selected: true,
            scanned: false,
            items: Vec::new(),
            recycle_size: 0,
            recycle_count: 0,
            denied: 0,
        }
    }

    /// Bản sao chỉ có cấu hình (không kèm danh sách file) để gửi sang luồng quét.
    pub fn blank(&self) -> Self {
        Category {
            icon: self.icon,
            name: self.name.clone(),
            desc: self.desc.clone(),
            kind: self.kind,
            roots: self.roots.clone(),
            recursive: self.recursive,
            ext: self.ext,
            min_age_hours: self.min_age_hours,
            needs_admin: self.needs_admin,
            process: self.process,
            selected: self.selected,
            scanned: false,
            items: Vec::new(),
            recycle_size: 0,
            recycle_count: 0,
            denied: 0,
        }
    }

    pub fn total(&self) -> (u64, u64) {
        match self.kind {
            CatKind::RecycleBin => (self.recycle_count, self.recycle_size),
            CatKind::Files => (
                self.items.len() as u64,
                self.items.iter().map(|i| i.size).sum(),
            ),
        }
    }

    pub fn selected_total(&self, admin: bool) -> (u64, u64) {
        if !self.selected || !self.scanned || (self.needs_admin && !admin) {
            return (0, 0);
        }
        match self.kind {
            CatKind::RecycleBin => (self.recycle_count, self.recycle_size),
            CatKind::Files => self
                .items
                .iter()
                .filter(|i| i.selected)
                .fold((0, 0), |a, i| (a.0 + 1, a.1 + i.size)),
        }
    }
}

pub fn build_categories() -> Vec<Category> {
    let mut cats = Vec::new();
    let win = windows_dir();
    let local = env_dir("LOCALAPPDATA");

    let user_temp = std::env::temp_dir();
    let mut c = Category::new(
        "📄",
        "Tệp tạm của người dùng (%TEMP%)",
        "File tạm do ứng dụng tạo ra. Chỉ xoá file cũ hơn 24 giờ, bỏ qua file đang được sử dụng.",
        vec![user_temp.clone()],
    );
    c.min_age_hours = 24;
    cats.push(c);

    let win_temp = win.join("Temp");
    if !same_path(&win_temp, &user_temp) {
        let mut c = Category::new(
            "🗂",
            "Tệp tạm của Windows",
            "File tạm của hệ thống và trình cài đặt (C:\\Windows\\Temp). Chỉ xoá file cũ hơn 24 giờ.",
            vec![win_temp],
        );
        c.min_age_hours = 24;
        c.needs_admin = true;
        cats.push(c);
    }

    let mut c = Category::new(
        "⚡",
        "Prefetch",
        "Dữ liệu tăng tốc mở ứng dụng (*.pf). Windows sẽ tự tạo lại; lần mở app đầu tiên sau khi dọn có thể chậm hơn chút.",
        vec![win.join("Prefetch")],
    );
    c.recursive = false;
    c.ext = Some("pf");
    c.needs_admin = true;
    c.selected = false;
    cats.push(c);

    if let Some(local) = &local {
        let chromium: [(&str, &str, PathBuf); 6] = [
            ("Google Chrome", "chrome.exe", local.join(r"Google\Chrome\User Data")),
            ("Microsoft Edge", "msedge.exe", local.join(r"Microsoft\Edge\User Data")),
            ("Cốc Cốc", "browser.exe", local.join(r"CocCoc\Browser\User Data")),
            ("Brave", "brave.exe", local.join(r"BraveSoftware\Brave-Browser\User Data")),
            ("Opera", "opera.exe", local.join(r"Opera Software\Opera Stable")),
            ("Opera GX", "opera.exe", local.join(r"Opera Software\Opera GX Stable")),
        ];
        for (name, process, dir) in chromium {
            let roots = chromium_cache_dirs(&dir);
            if roots.is_empty() {
                continue;
            }
            let mut c = Category::new(
                "🌐",
                &format!("Bộ nhớ đệm {name}"),
                "Chỉ xoá Cache, Code Cache, GPUCache. Không đụng tới mật khẩu, cookie, lịch sử, dấu trang.",
                roots,
            );
            c.process = Some(process);
            cats.push(c);
        }

        let ff_roots = firefox_cache_dirs(&local.join(r"Mozilla\Firefox\Profiles"));
        if !ff_roots.is_empty() {
            let mut c = Category::new(
                "🌐",
                "Bộ nhớ đệm Firefox",
                "Chỉ xoá cache2 và startupCache. Không đụng tới mật khẩu, cookie, lịch sử, dấu trang.",
                ff_roots,
            );
            c.process = Some("firefox.exe");
            cats.push(c);
        }
    }

    let mut c = Category::new(
        "🗑",
        "Thùng rác",
        "Xoá vĩnh viễn toàn bộ file trong Thùng rác trên mọi ổ đĩa.",
        vec![],
    );
    c.kind = CatKind::RecycleBin;
    cats.push(c);

    cats
}

const CHROMIUM_PROFILE_CACHES: [&str; 7] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Media Cache",
];
const CHROMIUM_TOP_CACHES: [&str; 3] = ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"];

fn chromium_cache_dirs(user_data: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if !user_data.is_dir() {
        return v;
    }
    let mut push_existing = |p: PathBuf| {
        if p.is_dir() && !v.iter().any(|x: &PathBuf| same_path(x, &p)) {
            v.push(p);
        }
    };
    for name in CHROMIUM_TOP_CACHES {
        push_existing(user_data.join(name));
    }
    // Opera: chính thư mục User Data cũng là một profile.
    for name in CHROMIUM_PROFILE_CACHES {
        push_existing(user_data.join(name));
    }
    if let Ok(rd) = fs::read_dir(user_data) {
        for e in rd.flatten() {
            let p = e.path();
            let Ok(md) = fs::symlink_metadata(&p) else { continue };
            if !md.is_dir() || is_reparse(&md) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let is_profile = name == "Default"
                || name.starts_with("Profile ")
                || name == "Guest Profile"
                || p.join("Preferences").is_file();
            if is_profile {
                for sub in CHROMIUM_PROFILE_CACHES {
                    push_existing(p.join(sub));
                }
            }
        }
    }
    v
}

fn firefox_cache_dirs(profiles: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir(profiles) {
        for e in rd.flatten() {
            for sub in ["cache2", "startupCache"] {
                let p = e.path().join(sub);
                if p.is_dir() {
                    v.push(p);
                }
            }
        }
    }
    v
}

pub fn scan(mut cats: Vec<Category>) -> Vec<Category> {
    let now = SystemTime::now();
    for c in cats.iter_mut() {
        match c.kind {
            CatKind::RecycleBin => {
                let (size, count) = query_recycle_bin();
                c.recycle_size = size;
                c.recycle_count = count;
            }
            CatKind::Files => {
                for root in c.roots.clone() {
                    walk(&root, c, now, 0);
                }
                c.items.sort_by(|a, b| b.size.cmp(&a.size));
            }
        }
        c.scanned = true;
    }
    cats
}

fn walk(dir: &Path, c: &mut Category, now: SystemTime, depth: u32) {
    if depth > 64 {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => {
            c.denied += 1;
            return;
        }
    };
    for e in rd.flatten() {
        let path = e.path();
        let md = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                c.denied += 1;
                continue;
            }
        };
        if is_reparse(&md) {
            continue; // Không đi theo / không xoá symlink, junction.
        }
        if md.is_dir() {
            if c.recursive {
                walk(&path, c, now, depth + 1);
            }
            continue;
        }
        if let Some(ext) = c.ext {
            let ok = path
                .extension()
                .map(|x| x.to_string_lossy().eq_ignore_ascii_case(ext))
                .unwrap_or(false);
            if !ok {
                continue;
            }
        }
        if c.min_age_hours > 0 && is_too_new(&md, now, c.min_age_hours) {
            continue;
        }
        c.items.push(CleanItem {
            path,
            size: md.len(),
            selected: true,
        });
    }
}

fn is_too_new(md: &fs::Metadata, now: SystemTime, hours: u64) -> bool {
    let newest = md.modified().ok().max(md.created().ok());
    match newest {
        Some(t) => now
            .duration_since(t)
            .map(|d| d.as_secs() < hours * 3600)
            .unwrap_or(true),
        None => true,
    }
}

#[derive(Clone, Default)]
pub struct CleanReport {
    pub deleted: usize,
    pub freed: u64,
    pub failed: usize,
    pub recycle_error: Option<String>,
}

/// Xoá các mục đã chọn. `cats` chỉ chứa hạng mục được chọn và file được chọn.
pub fn clean(cats: Vec<Category>) -> CleanReport {
    let mut r = CleanReport::default();
    let now = SystemTime::now();
    for c in cats {
        match c.kind {
            CatKind::RecycleBin => {
                if c.recycle_count > 0 {
                    match empty_recycle_bin() {
                        Ok(()) => {
                            r.freed += c.recycle_size;
                            r.deleted += c.recycle_count as usize;
                        }
                        Err(e) => r.recycle_error = Some(e),
                    }
                }
            }
            CatKind::Files => {
                for it in &c.items {
                    // Chốt an toàn: file phải nằm trong thư mục gốc của hạng mục.
                    if !c.roots.iter().any(|root| is_under(&it.path, root)) {
                        r.failed += 1;
                        continue;
                    }
                    match remove_file_force(&it.path) {
                        Ok(()) => {
                            r.deleted += 1;
                            r.freed += it.size;
                        }
                        Err(_) => r.failed += 1,
                    }
                }
                if c.recursive {
                    for root in &c.roots {
                        remove_empty_dirs(root, true, now, c.min_age_hours);
                    }
                }
            }
        }
    }
    r
}

/// Xoá các thư mục con rỗng (không xoá chính thư mục gốc).
fn remove_empty_dirs(dir: &Path, is_root: bool, now: SystemTime, min_age_hours: u64) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(md) = fs::symlink_metadata(&p) else { continue };
        if md.is_dir() && !is_reparse(&md) {
            remove_empty_dirs(&p, false, now, min_age_hours);
        }
    }
    if is_root {
        return;
    }
    if min_age_hours > 0 {
        // Dùng thời điểm tạo (thời điểm sửa đã thay đổi khi xoá file bên trong).
        let created = fs::metadata(dir).and_then(|m| m.created()).ok();
        let old_enough = created
            .and_then(|t| now.duration_since(t).ok())
            .map(|d| d.as_secs() >= min_age_hours * 3600)
            .unwrap_or(false);
        if !old_enough {
            return;
        }
    }
    let _ = fs::remove_dir(dir); // Chỉ thành công khi thư mục rỗng.
}

fn query_recycle_bin() -> (u64, u64) {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr == 0 {
        (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64)
    } else {
        (0, 0)
    }
}

fn empty_recycle_bin() -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::SHEmptyRecycleBinW;
    const SHERB_NOCONFIRMATION: u32 = 0x1;
    const SHERB_NOPROGRESSUI: u32 = 0x2;
    const SHERB_NOSOUND: u32 = 0x4;
    let hr = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    if hr == 0 {
        Ok(())
    } else {
        Err(format!("Không dọn được Thùng rác (mã lỗi 0x{:08X})", hr as u32))
    }
}
