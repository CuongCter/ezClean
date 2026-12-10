//! Giao diện chính của ezClean (egui).

use crate::apps::{self, AppInfo, AppKind, Leftover};
use crate::cleaner::{self, CatKind, Category, CleanReport};
use crate::install;
use crate::jobs::{poll, Job};
use crate::processes::{self, ProcGroup};
use crate::services::{self, ServiceInfo};
use crate::startup::{self, StartupItem};
use crate::tasks::{self, TaskInfo};
use crate::util::*;
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke};
use egui_extras::{Column, TableBuilder};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use crate::sysmon::{self, CpuTracker, DiskInfo};

const ACCENT: Color32 = Color32::from_rgb(14, 150, 120);
const DANGER: Color32 = Color32::from_rgb(205, 60, 60);
const WARN: Color32 = Color32::from_rgb(205, 130, 20);
const ROW_H: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Cleaner,
    Apps,
    Startup,
    Processes,
    Services,
    Tasks,
}

const TABS: [(Tab, &str, &str); 7] = [
    (Tab::Overview, "🏠", "Tổng quan"),
    (Tab::Cleaner, "🗑", "Dọn dẹp"),
    (Tab::Apps, "📦", "Ứng dụng"),
    (Tab::Startup, "🚀", "Khởi động"),
    (Tab::Processes, "📊", "Tiến trình"),
    (Tab::Services, "🔧", "Dịch vụ"),
    (Tab::Tasks, "⏰", "Tác vụ hẹn giờ"),
];

enum Confirm {
    Clean { files: u64, bytes: u64 },
    Uninstall(AppInfo),
    DeleteLeftovers,
    Kill(ProcGroup),
    ServiceMode { name: String, display: String, mode: &'static str, label: &'static str },
    ServiceStop { name: String, display: String },
}

#[derive(Clone, Copy)]
enum After {
    Startup,
    Processes,
    Services,
    Tasks,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppFilter {
    All,
    Desktop,
    Store,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppSort {
    Name,
    Publisher,
    Size,
    Date,
}

pub struct EzCleanApp {
    tab: Tab,
    admin: bool,
    /// (tổng RAM, RAM đang dùng)
    mem: (u64, u64),
    disks: Vec<DiskInfo>,
    last_sys_refresh: Instant,

    // Dọn dẹp
    cats: Vec<Category>,
    scan_job: Option<Job<Vec<Category>>>,
    clean_job: Option<Job<CleanReport>>,
    last_clean: Option<CleanReport>,
    detail_cat: Option<usize>,

    // Ứng dụng
    apps: Vec<AppInfo>,
    apps_loaded: bool,
    apps_warn: Option<String>,
    apps_job: Option<Job<(Vec<AppInfo>, Option<String>)>>,
    app_search: String,
    app_filter: AppFilter,
    app_sort: AppSort,
    app_sort_asc: bool,
    uninstall_job: Option<Job<Result<String, String>>>,
    uninstalling: Option<AppInfo>,
    pending_check: Option<AppInfo>,
    last_uninstalled: Option<AppInfo>,
    leftovers: Vec<Leftover>,
    leftover_for: String,
    leftover_open: bool,
    leftover_job: Option<Job<Vec<Leftover>>>,
    leftover_del_job: Option<Job<(usize, u64, usize)>>,

    // Khởi động
    startup: Vec<StartupItem>,
    startup_loaded: bool,
    startup_job: Option<Job<Vec<StartupItem>>>,

    // Tiến trình
    procs: Vec<ProcGroup>,
    procs_loaded: bool,
    proc_job: Option<Job<(CpuTracker, Vec<ProcGroup>)>>,
    proc_sys: Option<CpuTracker>,
    proc_search: String,
    proc_bg_only: bool,
    proc_auto: bool,
    proc_last: Instant,

    // Dịch vụ
    services: Result<Vec<ServiceInfo>, String>,
    services_loaded: bool,
    svc_job: Option<Job<Result<Vec<ServiceInfo>, String>>>,
    svc_show_windows: bool,
    svc_search: String,

    // Tác vụ hẹn giờ
    tasks: Result<Vec<TaskInfo>, String>,
    tasks_loaded: bool,
    task_job: Option<Job<Result<Vec<TaskInfo>, String>>>,
    task_show_ms: bool,
    task_search: String,

    action_job: Option<Job<Result<String, String>>>,
    action_after: Option<After>,
    confirm: Option<Confirm>,
    toast: Option<(String, bool, Instant)>,

    // Tự cài đặt
    install_prompt: bool,
    install_exists: bool,
    install_desktop: bool,
    install_job: Option<Job<Result<PathBuf, String>>>,
}

impl EzCleanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let mut app = EzCleanApp {
            tab: Tab::Overview,
            admin: is_admin(),
            mem: sysmon::memory(),
            disks: read_disks(),
            last_sys_refresh: Instant::now(),
            cats: cleaner::build_categories(),
            scan_job: None,
            clean_job: None,
            last_clean: None,
            detail_cat: None,
            apps: Vec::new(),
            apps_loaded: false,
            apps_warn: None,
            apps_job: None,
            app_search: String::new(),
            app_filter: AppFilter::All,
            app_sort: AppSort::Name,
            app_sort_asc: true,
            uninstall_job: None,
            uninstalling: None,
            pending_check: None,
            last_uninstalled: None,
            leftovers: Vec::new(),
            leftover_for: String::new(),
            leftover_open: false,
            leftover_job: None,
            leftover_del_job: None,
            startup: Vec::new(),
            startup_loaded: false,
            startup_job: None,
            procs: Vec::new(),
            procs_loaded: false,
            proc_job: None,
            proc_sys: None,
            proc_search: String::new(),
            proc_bg_only: false,
            proc_auto: true,
            proc_last: Instant::now(),
            services: Ok(Vec::new()),
            services_loaded: false,
            svc_job: None,
            svc_show_windows: false,
            svc_search: String::new(),
            tasks: Ok(Vec::new()),
            tasks_loaded: false,
            task_job: None,
            task_show_ms: false,
            task_search: String::new(),
            action_job: None,
            action_after: None,
            confirm: None,
            toast: None,
            install_prompt: !install::running_installed(),
            install_exists: install::is_installed(),
            install_desktop: true,
            install_job: None,
        };
        app.start_all(&cc.egui_ctx);
        app
    }

    // ------------------------------------------------------------------
    // Khởi chạy tác vụ nền
    // ------------------------------------------------------------------

    fn start_all(&mut self, ctx: &egui::Context) {
        self.start_scan(ctx);
        self.start_apps(ctx);
        self.start_startup(ctx);
        self.start_procs(ctx);
        self.start_services(ctx);
        self.start_tasks(ctx);
        self.mem = sysmon::memory();
        self.disks = read_disks();
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scan_job.is_some() || self.clean_job.is_some() {
            return;
        }
        let defs: Vec<Category> = self.cats.iter().map(|c| c.blank()).collect();
        self.scan_job = Some(Job::spawn(ctx, move || cleaner::scan(defs)));
    }

    fn start_apps(&mut self, ctx: &egui::Context) {
        if self.apps_job.is_none() {
            self.apps_job = Some(Job::spawn(ctx, apps::list_apps));
        }
    }

    fn start_startup(&mut self, ctx: &egui::Context) {
        if self.startup_job.is_none() {
            self.startup_job = Some(Job::spawn(ctx, startup::list_startup));
        }
    }

    fn start_procs(&mut self, ctx: &egui::Context) {
        if self.proc_job.is_some() {
            return;
        }
        let mut sys = self.proc_sys.take().unwrap_or_default();
        self.proc_last = Instant::now();
        self.proc_job = Some(Job::spawn(ctx, move || {
            let v = processes::snapshot(&mut sys);
            (sys, v)
        }));
    }

    fn start_services(&mut self, ctx: &egui::Context) {
        if self.svc_job.is_none() {
            self.svc_job = Some(Job::spawn(ctx, services::list_services));
        }
    }

    fn start_tasks(&mut self, ctx: &egui::Context) {
        if self.task_job.is_none() {
            self.task_job = Some(Job::spawn(ctx, tasks::list_tasks));
        }
    }

    fn start_action(
        &mut self,
        ctx: &egui::Context,
        after: After,
        f: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        if self.action_job.is_some() {
            self.toast("Đang thực hiện thao tác khác, vui lòng đợi...", true);
            return;
        }
        self.action_after = Some(after);
        self.action_job = Some(Job::spawn(ctx, f));
    }

    fn any_loading(&self) -> bool {
        self.scan_job.is_some()
            || self.apps_job.is_some()
            || self.startup_job.is_some()
            || self.svc_job.is_some()
            || self.task_job.is_some()
    }

    fn toast(&mut self, msg: impl Into<String>, is_err: bool) {
        self.toast = Some((msg.into(), is_err, Instant::now()));
    }

    fn elevate(&mut self, ctx: &egui::Context) {
        if relaunch_as_admin() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            self.toast("Không thể chạy với quyền Admin (có thể bạn đã huỷ hộp thoại UAC)", true);
        }
    }

    // ------------------------------------------------------------------
    // Nhận kết quả tác vụ nền
    // ------------------------------------------------------------------

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        if let Some(r) = poll(&mut self.install_job) {
            match r {
                Ok(exe) => {
                    if install::launch(&exe) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.install_prompt = false;
                        self.toast("Đã cài xong, nhưng không mở được bản đã cài. Hãy mở ezClean từ Start Menu.", true);
                    }
                }
                Err(e) => self.toast(e, true),
            }
        }
        if let Some(c) = poll(&mut self.scan_job) {
            self.cats = c;
        }
        if let Some(r) = poll(&mut self.clean_job) {
            let mut msg = format!(
                "Đã dọn xong: xoá {} mục, giải phóng {}",
                r.deleted,
                fmt_size(r.freed)
            );
            if r.failed > 0 {
                msg += &format!(" • bỏ qua {} file đang được dùng/không có quyền", r.failed);
            }
            self.toast(msg, false);
            if let Some(e) = &r.recycle_error {
                self.toast(e.clone(), true);
            }
            self.last_clean = Some(r);
            self.disks = read_disks();
            self.start_scan(ctx);
        }
        if let Some((list, warn)) = poll(&mut self.apps_job) {
            self.apps = list;
            self.apps_warn = warn;
            self.apps_loaded = true;
            if let Some(app) = self.pending_check.take() {
                if self.apps.iter().any(|a| a.id == app.id) {
                    self.toast(
                        format!(
                            "{} vẫn còn trong danh sách. Nếu trình gỡ vẫn đang chạy, hãy hoàn tất rồi bấm \"Quét phần sót\".",
                            app.name
                        ),
                        true,
                    );
                } else {
                    self.start_leftover_scan(ctx, app);
                }
            }
        }
        if let Some(res) = poll(&mut self.uninstall_job) {
            let app = self.uninstalling.take();
            match res {
                Ok(msg) => {
                    self.toast(msg, false);
                    self.pending_check = app.clone();
                    self.last_uninstalled = app;
                }
                Err(e) => self.toast(e, true),
            }
            self.start_apps(ctx);
        }
        if let Some(list) = poll(&mut self.leftover_job) {
            if list.is_empty() {
                self.toast(
                    format!("Không tìm thấy thư mục sót lại của {}", self.leftover_for),
                    false,
                );
            } else {
                self.leftover_open = true;
            }
            self.leftovers = list;
        }
        if let Some((ok, freed, fail)) = poll(&mut self.leftover_del_job) {
            let mut msg = format!("Đã xoá {ok} thư mục sót, giải phóng {}", fmt_size(freed));
            if fail > 0 {
                msg += &format!(" • {fail} thư mục không xoá được (thiếu quyền hoặc đang dùng)");
            }
            self.toast(msg, fail > 0);
            self.leftovers.clear();
            self.leftover_open = false;
            self.last_uninstalled = None;
            self.disks = read_disks();
        }
        if let Some(list) = poll(&mut self.startup_job) {
            self.startup = list;
            self.startup_loaded = true;
        }
        if let Some((sys, list)) = poll(&mut self.proc_job) {
            self.proc_sys = Some(sys);
            self.procs = list;
            self.procs_loaded = true;
        }
        if let Some(r) = poll(&mut self.svc_job) {
            self.services = r;
            self.services_loaded = true;
        }
        if let Some(r) = poll(&mut self.task_job) {
            self.tasks = r;
            self.tasks_loaded = true;
        }
        if let Some(r) = poll(&mut self.action_job) {
            match r {
                Ok(m) => self.toast(m, false),
                Err(e) => self.toast(e, true),
            }
            match self.action_after.take() {
                Some(After::Startup) => self.start_startup(ctx),
                Some(After::Processes) => self.start_procs(ctx),
                Some(After::Services) => self.start_services(ctx),
                Some(After::Tasks) => self.start_tasks(ctx),
                None => {}
            }
        }
    }

    fn start_leftover_scan(&mut self, ctx: &egui::Context, app: AppInfo) {
        if self.leftover_job.is_some() {
            return;
        }
        self.leftover_for = app.name.clone();
        let others: Vec<String> = self
            .apps
            .iter()
            .filter(|a| a.id != app.id)
            .map(|a| a.location.clone())
            .collect();
        self.leftover_job = Some(Job::spawn(ctx, move || apps::find_leftovers(&app, &others)));
    }

    fn execute(&mut self, c: Confirm, ctx: &egui::Context) {
        match c {
            Confirm::Clean { .. } => {
                let admin = self.admin;
                let todo: Vec<Category> = self
                    .cats
                    .iter()
                    .filter(|c| c.selected && c.scanned && (admin || !c.needs_admin))
                    .map(|c| {
                        let mut b = c.blank();
                        b.recycle_count = c.recycle_count;
                        b.recycle_size = c.recycle_size;
                        b.items = c.items.iter().filter(|i| i.selected).cloned().collect();
                        b
                    })
                    .collect();
                self.detail_cat = None;
                self.clean_job = Some(Job::spawn(ctx, move || cleaner::clean(todo)));
            }
            Confirm::Uninstall(app) => {
                self.uninstalling = Some(app.clone());
                self.uninstall_job = Some(Job::spawn(ctx, move || apps::uninstall(&app)));
            }
            Confirm::DeleteLeftovers => {
                let sel: Vec<Leftover> =
                    self.leftovers.iter().filter(|l| l.selected).cloned().collect();
                self.leftover_del_job = Some(Job::spawn(ctx, move || apps::delete_leftovers(sel)));
            }
            Confirm::Kill(g) => {
                let pids = g.pids.clone();
                self.start_action(ctx, After::Processes, move || processes::kill_pids(&pids));
            }
            Confirm::ServiceMode { name, mode, .. } => {
                self.start_action(ctx, After::Services, move || {
                    services::set_start_mode(&name, mode)
                });
            }
            Confirm::ServiceStop { name, .. } => {
                self.start_action(ctx, After::Services, move || services::stop(&name));
            }
        }
    }
}

impl eframe::App for EzCleanApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_jobs(ctx);

        if self.tab == Tab::Processes && self.proc_auto {
            if self.proc_job.is_none() && self.proc_last.elapsed() > Duration::from_secs(3) {
                self.start_procs(ctx);
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.tab == Tab::Overview && self.last_sys_refresh.elapsed() > Duration::from_secs(2) {
            self.mem = sysmon::memory();
            self.last_sys_refresh = Instant::now();
        }
        if self.tab == Tab::Overview {
            ctx.request_repaint_after(Duration::from_secs(2));
        }

        self.ui_nav(ctx);
        self.ui_status(ctx);

        let enabled = self.confirm.is_none() && !self.install_prompt;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(&ctx.style())
                    .inner_margin(egui::Margin::symmetric(22.0, 16.0)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| match self.tab {
                    Tab::Overview => self.ui_overview(ui),
                    Tab::Cleaner => self.ui_cleaner(ui),
                    Tab::Apps => self.ui_apps(ui),
                    Tab::Startup => self.ui_startup(ui),
                    Tab::Processes => self.ui_processes(ui),
                    Tab::Services => self.ui_services(ui),
                    Tab::Tasks => self.ui_tasks(ui),
                });
            });

        self.ui_detail_window(ctx);
        self.ui_leftover_window(ctx);
        self.ui_confirm(ctx);
        self.ui_install_window(ctx);
    }
}

// ----------------------------------------------------------------------
// Hộp thoại cài đặt (khi chạy exe chưa nằm trong thư mục cài đặt)
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_install_window(&mut self, ctx: &egui::Context) {
        if !self.install_prompt {
            return;
        }
        let installed = self.install_exists;
        let busy = self.install_job.is_some();
        let dir = install::install_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let mut action: Option<u8> = None;
        let mut desktop = self.install_desktop;
        egui::Window::new("Cài đặt ezClean")
            .id(egui::Id::new("install_dialog"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(470.0)
            .frame(
                egui::Frame::window(&ctx.style())
                    .inner_margin(22.0)
                    .rounding(12.0),
            )
            .show(ctx, |ui| {
                ui.set_max_width(470.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("✨").size(34.0).color(ACCENT));
                    ui.vertical(|ui| {
                        let title = if installed { "Cập nhật ezClean" } else { "Cài ezClean vào máy" };
                        ui.label(RichText::new(title).size(20.0).strong());
                        ui.label(RichText::new(format!("Phiên bản {}", install::VERSION)).weak());
                    });
                });
                ui.add_space(10.0);
                if installed {
                    ui.label("ezClean đã được cài trên máy này. Bạn có thể cập nhật bản đã cài bằng file này, hoặc mở luôn bản đã cài.");
                } else {
                    ui.label("Cài một lần, lần sau chỉ cần bấm vào biểu tượng ezClean ở Start Menu hoặc Desktop. Không cần quyền Admin, có thể gỡ trong Cài đặt › Ứng dụng.");
                }
                ui.add_space(4.0);
                ui.label(RichText::new(format!("📁 {dir}")).small().weak());
                ui.add_space(6.0);
                ui.checkbox(&mut desktop, "Tạo biểu tượng trên Desktop");
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let label = if installed { "⬆  Cập nhật & mở" } else { "⬇  Cài đặt" };
                    if ui.add_enabled(!busy, colored_button(label, ACCENT).min_size(egui::vec2(130.0, 32.0))).clicked() {
                        action = Some(1);
                    }
                    if installed && ui.add_enabled(!busy, egui::Button::new("Mở bản đã cài").min_size(egui::vec2(0.0, 32.0))).clicked() {
                        action = Some(2);
                    }
                    if ui.add_enabled(!busy, egui::Button::new("Chạy luôn, không cài").min_size(egui::vec2(0.0, 32.0))).clicked() {
                        action = Some(3);
                    }
                    if busy {
                        ui.spinner();
                        ui.label("Đang cài đặt...");
                    }
                });
            });
        self.install_desktop = desktop;
        match action {
            Some(1) => {
                self.install_job = Some(Job::spawn(ctx, move || install::install(desktop)));
            }
            Some(2) => {
                if let Some(exe) = install::installed_exe() {
                    if install::launch(&exe) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.toast("Không mở được bản đã cài", true);
                    }
                }
            }
            Some(3) => self.install_prompt = false,
            _ => {}
        }
    }
}

// ----------------------------------------------------------------------
// Khung chung
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(215.0)
            .show(ctx, |ui| {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("✨").size(24.0).color(ACCENT));
                    ui.label(RichText::new("ezClean").size(26.0).strong().color(ACCENT));
                });
                ui.label(RichText::new("Dọn dẹp & tối ưu Windows").weak());
                ui.add_space(18.0);
                for (tab, icon, label) in TABS {
                    if nav_item(ui, self.tab == tab, icon, label).clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(2.0);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(12.0);
                    if self.admin {
                        ui.label(RichText::new("🛡 Đang chạy với quyền Admin").color(ACCENT));
                    } else {
                        if ui.button("🛡  Chạy với quyền Admin").clicked() {
                            let ctx = ui.ctx().clone();
                            self.elevate(&ctx);
                        }
                        ui.label(RichText::new("Đang chạy với quyền thường").small().weak());
                    }
                });
            });
    }

    fn ui_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some((msg, err, t)) = &self.toast {
                        if t.elapsed() < Duration::from_secs(12) {
                            let color = if *err { DANGER } else { ACCENT };
                            let icon = if *err { "⚠" } else { "✔" };
                            ui.label(RichText::new(format!("{icon} {msg}")).color(color));
                            ctx.request_repaint_after(Duration::from_secs(1));
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("ezClean v0.1.0").small().weak());
                        if self.any_loading() {
                            ui.spinner();
                        }
                    });
                });
            });
    }

    fn admin_notice(&mut self, ui: &mut egui::Ui, text: &str) {
        if self.admin {
            return;
        }
        let mut clicked = false;
        notice_frame(ui, WARN, |ui| {
            ui.label(RichText::new(format!("🔒 {text}")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("🛡 Chạy lại với quyền Admin").clicked() {
                    clicked = true;
                }
            });
        });
        if clicked {
            let ctx = ui.ctx().clone();
            self.elevate(&ctx);
        }
        ui.add_space(6.0);
    }

    fn ui_confirm(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let (title, body, ok_label): (&str, String, &str) = match c {
            Confirm::Clean { files, bytes } => (
                "Xác nhận dọn dẹp",
                format!(
                    "Xoá vĩnh viễn {files} mục ({}).\nThao tác này không thể hoàn tác. File đang được sử dụng sẽ tự động được bỏ qua.",
                    fmt_size(*bytes)
                ),
                "✨ Dọn dẹp",
            ),
            Confirm::Uninstall(app) => (
                "Gỡ cài đặt ứng dụng",
                format!(
                    "Gỡ cài đặt \"{}\"?\n\nezClean sẽ chạy trình gỡ chính thức của ứng dụng{}. Sau khi gỡ xong, ezClean sẽ quét các thư mục còn sót lại để bạn chọn xoá.",
                    app.name,
                    if app.kind == AppKind::Desktop { " (làm theo hướng dẫn trên cửa sổ trình gỡ)" } else { "" }
                ),
                "🗑 Gỡ cài đặt",
            ),
            Confirm::DeleteLeftovers => {
                let sel: Vec<&Leftover> = self.leftovers.iter().filter(|l| l.selected).collect();
                let total: u64 = sel.iter().map(|l| l.size).sum();
                let list: String = sel
                    .iter()
                    .map(|l| format!("• {}", l.path.display()))
                    .collect::<Vec<_>>()
                    .join("\n");
                (
                    "Xoá phần sót lại",
                    format!(
                        "Xoá vĩnh viễn {} thư mục ({}):\n{list}\n\nThao tác này không thể hoàn tác.",
                        sel.len(),
                        fmt_size(total)
                    ),
                    "🗑 Xoá",
                )
            }
            Confirm::Kill(g) => (
                "Kết thúc tiến trình",
                format!(
                    "Kết thúc {} tiến trình \"{}\"?\nDữ liệu chưa lưu trong ứng dụng này sẽ bị mất.",
                    g.pids.len(),
                    g.name
                ),
                "⏹ Kết thúc",
            ),
            Confirm::ServiceMode { display, label, .. } => (
                "Đổi kiểu khởi động dịch vụ",
                format!(
                    "Đổi dịch vụ \"{display}\" sang \"{label}\"?\nVô hiệu hoá dịch vụ cần thiết có thể làm ứng dụng liên quan ngừng hoạt động. Bạn có thể đổi lại bất cứ lúc nào."
                ),
                "Đồng ý",
            ),
            Confirm::ServiceStop { display, .. } => (
                "Dừng dịch vụ",
                format!("Dừng dịch vụ \"{display}\"?\nỨng dụng phụ thuộc vào dịch vụ này có thể ngừng hoạt động."),
                "⏹ Dừng",
            ),
        };
        let mut result: Option<bool> = None;
        egui::Window::new(title)
            .id(egui::Id::new("confirm_dialog"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.set_max_width(520.0);
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    ui.label(body);
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add(colored_button(ok_label, DANGER)).clicked() {
                        result = Some(true);
                    }
                    if ui.button("Huỷ").clicked() {
                        result = Some(false);
                    }
                });
            });
        if let Some(ok) = result {
            if let Some(c) = self.confirm.take() {
                if ok {
                    self.execute(c, ctx);
                }
            }
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Tổng quan
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_overview(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Tổng quan hệ thống").strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(colored_button("🔍  Quét toàn bộ", ACCENT)).clicked() {
                    self.start_all(&ctx);
                }
                if self.any_loading() {
                    ui.spinner();
                    ui.label(RichText::new("Đang quét...").weak());
                }
            });
        });
        ui.add_space(12.0);

        let mut goto: Option<Tab> = None;
        let (files, bytes) = self
            .cats
            .iter()
            .fold((0u64, 0u64), |a, c| { let t = c.total(); (a.0 + t.0, a.1 + t.1) });
        let en = self.startup.iter().filter(|s| s.enabled).count();
        let bg = self.procs.iter().filter(|g| g.is_background()).count();
        // Thẻ ổ đĩa
        let disk_cards: Vec<CardSpec> = self
            .disks
            .iter()
            .map(|d| {
                let used = d.total.saturating_sub(d.avail);
                CardSpec {
                    icon: "💽",
                    title: format!("Ổ {}", d.mount),
                    value: format!("{} trống", fmt_size(d.avail)),
                    sub: format!("Đã dùng {} / {}", fmt_size(used), fmt_size(d.total)),
                    loading: false,
                    frac: Some(if d.total > 0 { used as f32 / d.total as f32 } else { 0.0 }),
                    goto: None,
                }
            })
            .collect();

        // Thẻ thống kê
        let (total_mem, used_mem) = self.mem;
        let desk = self.apps.iter().filter(|a| a.kind == AppKind::Desktop).count();
        let store = self.apps.len() - desk;
        let app_size: u64 = self.apps.iter().map(|a| a.size).sum();
        let n_procs: usize = self.procs.iter().map(|g| g.pids.len()).sum();
        let (svc_val, svc_sub) = match &self.services {
            Ok(list) => {
                let third: Vec<&ServiceInfo> = list.iter().filter(|s| !s.is_windows).collect();
                let running = third.iter().filter(|s| s.state == "Running").count();
                (format!("{running} đang chạy"), format!("{} dịch vụ bên thứ ba", third.len()))
            }
            Err(_) => ("—".into(), "Không đọc được".into()),
        };
        let (t_val, t_sub) = match &self.tasks {
            Ok(list) => {
                let third: Vec<&TaskInfo> = list.iter().filter(|t| !t.is_microsoft()).collect();
                let on = third.iter().filter(|t| t.enabled()).count();
                (format!("{on} đang bật"), format!("{} tác vụ bên thứ ba", third.len()))
            }
            Err(_) => ("—".into(), "Không đọc được".into()),
        };
        let scanned = self.cats.iter().any(|c| c.scanned);
        let stat_cards = vec![
            CardSpec {
                icon: "🗑",
                title: "Rác có thể dọn".into(),
                value: fmt_size(bytes),
                sub: format!("{files} mục • {} hạng mục", self.cats.len()),
                loading: !scanned && self.scan_job.is_some(),
                frac: None,
                goto: Some(Tab::Cleaner),
            },
            CardSpec {
                icon: "💾",
                title: "Bộ nhớ RAM".into(),
                value: format!("{:.0}%", used_mem as f64 * 100.0 / total_mem.max(1) as f64),
                sub: format!("{} / {}", fmt_size(used_mem), fmt_size(total_mem)),
                loading: false,
                frac: Some(used_mem as f32 / total_mem.max(1) as f32),
                goto: None,
            },
            CardSpec {
                icon: "📦",
                title: "Ứng dụng đã cài".into(),
                value: self.apps.len().to_string(),
                sub: format!("{desk} desktop • {store} Store • {}", fmt_size(app_size)),
                loading: !self.apps_loaded,
                frac: None,
                goto: Some(Tab::Apps),
            },
            CardSpec {
                icon: "🚀",
                title: "Khởi động cùng Windows".into(),
                value: format!("{en} đang bật"),
                sub: format!("Tổng {} mục", self.startup.len()),
                loading: !self.startup_loaded,
                frac: None,
                goto: Some(Tab::Startup),
            },
            CardSpec {
                icon: "📊",
                title: "Tiến trình".into(),
                value: n_procs.to_string(),
                sub: format!("{} ứng dụng • {bg} chạy ngầm", self.procs.len()),
                loading: !self.procs_loaded,
                frac: None,
                goto: Some(Tab::Processes),
            },
            CardSpec {
                icon: "🔧",
                title: "Dịch vụ".into(),
                value: svc_val,
                sub: svc_sub,
                loading: !self.services_loaded,
                frac: None,
                goto: Some(Tab::Services),
            },
            CardSpec {
                icon: "⏰",
                title: "Tác vụ hẹn giờ".into(),
                value: t_val,
                sub: t_sub,
                loading: !self.tasks_loaded,
                frac: None,
                goto: Some(Tab::Tasks),
            },
        ];

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            section_title(ui, "💽", "Ổ đĩa");
            if let Some(t) = card_grid(ui, &disk_cards) {
                goto = Some(t);
            }
            ui.add_space(8.0);
            section_title(ui, "📋", "Thống kê");
            if let Some(t) = card_grid(ui, &stat_cards) {
                goto = Some(t);
            }

            ui.add_space(8.0);
            section_title(ui, "💡", "Gợi ý");
            let mut tips: Vec<String> = Vec::new();
            if bytes > 200 * 1024 * 1024 {
                tips.push(format!("Có thể giải phóng khoảng {} trong mục Dọn dẹp.", fmt_size(bytes)));
            }
            if en > 8 {
                tips.push(format!(
                    "Có {en} ứng dụng khởi động cùng Windows – tắt bớt để máy khởi động nhanh hơn."
                ));
            }
            if bg > 15 {
                tips.push(format!("Có {bg} ứng dụng đang chạy ngầm – kiểm tra trong mục Tiến trình."));
            }
            if !self.admin {
                tips.push(
                    "Chạy ezClean với quyền Admin để dọn Windows Temp, Prefetch và quản lý dịch vụ.".into(),
                );
            }
            if tips.is_empty() {
                tips.push("Máy của bạn đang khá gọn gàng 👍".into());
            }
            for t in tips {
                ui.label(format!("•  {t}"));
            }
        });
        if let Some(t) = goto {
            self.tab = t;
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Dọn dẹp
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_cleaner(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_header(
            ui,
            "Dọn dẹp an toàn",
            "Quét → xem trước → chọn → xoá. Chỉ xoá file tạm và bộ nhớ đệm, không đụng tới dữ liệu cá nhân.",
        );
        let scanning = self.scan_job.is_some();
        let cleaning = self.clean_job.is_some();
        let admin = self.admin;
        let (sel_files, sel_bytes) = self.cats.iter().fold((0u64, 0u64), |a, c| {
            let t = c.selected_total(admin);
            (a.0 + t.0, a.1 + t.1)
        });

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!scanning && !cleaning, egui::Button::new("🔍  Quét lại"))
                .clicked()
            {
                self.start_scan(&ctx);
            }
            let label = format!("✨  Dọn dẹp {} mục ({})", sel_files, fmt_size(sel_bytes));
            if ui
                .add_enabled(
                    !scanning && !cleaning && sel_files > 0,
                    colored_button(&label, ACCENT),
                )
                .clicked()
            {
                self.confirm = Some(Confirm::Clean { files: sel_files, bytes: sel_bytes });
            }
            if scanning {
                ui.spinner();
                ui.label("Đang quét...");
            }
            if cleaning {
                ui.spinner();
                ui.label("Đang dọn dẹp...");
            }
        });
        ui.add_space(6.0);

        if let Some(r) = &self.last_clean {
            let text = format!(
                "✔ Lần dọn gần nhất: đã xoá {} mục, giải phóng {}{}",
                r.deleted,
                fmt_size(r.freed),
                if r.failed > 0 {
                    format!(" • bỏ qua {} file đang dùng/không có quyền", r.failed)
                } else {
                    String::new()
                }
            );
            notice_frame(ui, ACCENT, |ui| {
                ui.label(text);
            });
            ui.add_space(6.0);
        }
        self.admin_notice(ui, "Tệp tạm của Windows và Prefetch cần quyền Admin để dọn.");

        let running: HashSet<String> = self.procs.iter().map(|g| g.name.to_lowercase()).collect();
        let mut open_detail = None;
        let avail = ui.available_height();
        let cats = &mut self.cats;
        ui.push_id("clean_table", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(34.0))
                .column(Column::remainder().at_least(280.0).clip(true))
                .column(Column::exact(80.0))
                .column(Column::exact(100.0))
                .column(Column::exact(230.0).clip(true))
                .column(Column::exact(90.0))
                .min_scrolled_height(0.0)
                .max_scroll_height(avail)
                .header(28.0, |mut h| {
                    h.col(|_| {});
                    h.col(|ui| { ui.strong("Hạng mục"); });
                    h.col(|ui| { ui.strong("Số mục"); });
                    h.col(|ui| { ui.strong("Dung lượng"); });
                    h.col(|ui| { ui.strong("Ghi chú"); });
                    h.col(|_| {});
                })
                .body(|mut body| {
                    for (i, c) in cats.iter_mut().enumerate() {
                        body.row(52.0, |mut row| {
                            let locked = c.needs_admin && !admin;
                            row.col(|ui| {
                                ui.add_enabled(!locked, egui::Checkbox::new(&mut c.selected, ""));
                            });
                            row.col(|ui| {
                                ui.vertical(|ui| {
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(format!("{}  {}", c.icon, c.name)).strong());
                                    ui.add(egui::Label::new(RichText::new(&c.desc).small().weak()).truncate());
                                });
                            });
                            let (n, size) = c.total();
                            row.col(|ui| {
                                ui.label(if c.scanned { n.to_string() } else { "—".into() });
                            });
                            row.col(|ui| {
                                if c.scanned {
                                    ui.label(RichText::new(fmt_size(size)).strong());
                                } else {
                                    ui.label("—");
                                }
                            });
                            row.col(|ui| {
                                if locked {
                                    ui.label(RichText::new("🔒 Cần quyền Admin").color(WARN));
                                } else if c.process.map(|p| running.contains(p)).unwrap_or(false) {
                                    ui.label(RichText::new("⚠ Trình duyệt đang mở – nên đóng lại").color(WARN));
                                } else if !c.scanned {
                                    ui.label(RichText::new("Chưa quét").weak());
                                } else if c.min_age_hours > 0 {
                                    ui.label(RichText::new("Giữ lại file mới (< 24 giờ)").weak());
                                } else if c.denied > 0 {
                                    ui.label(RichText::new(format!("Bỏ qua {} mục không truy cập được", c.denied)).weak());
                                }
                            });
                            row.col(|ui| {
                                if c.kind == CatKind::Files && !c.items.is_empty() && ui.button("Chi tiết").clicked() {
                                    open_detail = Some(i);
                                }
                            });
                        });
                    }
                });
        });
        if open_detail.is_some() {
            self.detail_cat = open_detail;
        }
    }

    fn ui_detail_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.detail_cat else { return };
        let Some(c) = self.cats.get_mut(i) else {
            self.detail_cat = None;
            return;
        };
        let mut open = true;
        egui::Window::new(format!("Chi tiết: {}", c.name))
            .id(egui::Id::new("detail_window"))
            .open(&mut open)
            .default_size([780.0, 480.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Chọn tất cả").clicked() {
                        c.items.iter_mut().for_each(|it| it.selected = true);
                    }
                    if ui.button("Bỏ chọn tất cả").clicked() {
                        c.items.iter_mut().for_each(|it| it.selected = false);
                    }
                    let (n, b) = c
                        .items
                        .iter()
                        .filter(|it| it.selected)
                        .fold((0, 0u64), |a, it| (a.0 + 1, a.1 + it.size));
                    ui.label(format!("Đã chọn {n} / {} file • {}", c.items.len(), fmt_size(b)));
                });
                ui.separator();
                let row_h = 24.0;
                let n = c.items.len();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, n, |ui, range| {
                        for it in &mut c.items[range] {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut it.selected, "");
                                ui.add_sized([80.0, row_h], egui::Label::new(fmt_size(it.size)));
                                if ui.small_button("📂").on_hover_text("Mở vị trí file").clicked() {
                                    reveal(&it.path);
                                }
                                ui.add(egui::Label::new(it.path.to_string_lossy()).truncate());
                            });
                        }
                    });
            });
        if !open {
            self.detail_cat = None;
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Ứng dụng
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_apps(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_header(
            ui,
            "Ứng dụng đã cài",
            "Danh sách ứng dụng desktop và Microsoft Store. Gỡ bằng trình gỡ chính thức, sau đó quét thư mục còn sót.",
        );

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.app_search)
                    .hint_text("🔍 Tìm theo tên hoặc nhà phát hành...")
                    .desired_width(280.0),
            );
            egui::ComboBox::from_id_salt("app_filter")
                .selected_text(match self.app_filter {
                    AppFilter::All => "Tất cả",
                    AppFilter::Desktop => "Ứng dụng desktop",
                    AppFilter::Store => "Microsoft Store",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app_filter, AppFilter::All, "Tất cả");
                    ui.selectable_value(&mut self.app_filter, AppFilter::Desktop, "Ứng dụng desktop");
                    ui.selectable_value(&mut self.app_filter, AppFilter::Store, "Microsoft Store");
                });
            if ui.add_enabled(self.apps_job.is_none(), egui::Button::new("🔄 Làm mới")).clicked() {
                self.start_apps(&ctx);
            }
            if self.apps_job.is_some() {
                ui.spinner();
            }
        });
        ui.add_space(6.0);

        if let Some(w) = &self.apps_warn {
            let w = w.clone();
            notice_frame(ui, WARN, |ui| {
                ui.label(w);
            });
            ui.add_space(6.0);
        }
        if let Some(app) = &self.uninstalling {
            let name = app.name.clone();
            notice_frame(ui, ACCENT, |ui| {
                ui.spinner();
                ui.label(format!("Đang chờ trình gỡ của \"{name}\" hoàn tất..."));
            });
            ui.add_space(6.0);
        }
        if let Some(app) = self.last_uninstalled.clone() {
            let mut scan = false;
            let mut dismiss = false;
            let busy = self.leftover_job.is_some() || self.leftover_del_job.is_some();
            notice_frame(ui, ACCENT, |ui| {
                ui.label(format!("Vừa gỡ: {}", app.name));
                if ui.add_enabled(!busy, egui::Button::new("🔎 Quét phần sót")).clicked() {
                    scan = true;
                }
                if busy {
                    ui.spinner();
                }
                if ui.small_button("✖").on_hover_text("Ẩn").clicked() {
                    dismiss = true;
                }
            });
            if scan {
                self.start_leftover_scan(&ctx, app);
            }
            if dismiss {
                self.last_uninstalled = None;
            }
            ui.add_space(6.0);
        }

        // Lọc + sắp xếp
        let q = self.app_search.to_lowercase();
        let mut idx: Vec<usize> = (0..self.apps.len())
            .filter(|&i| {
                let a = &self.apps[i];
                let kind_ok = match self.app_filter {
                    AppFilter::All => true,
                    AppFilter::Desktop => a.kind == AppKind::Desktop,
                    AppFilter::Store => a.kind == AppKind::Store,
                };
                kind_ok
                    && (q.is_empty()
                        || a.name.to_lowercase().contains(&q)
                        || a.publisher.to_lowercase().contains(&q))
            })
            .collect();
        let (sort, asc) = (self.app_sort, self.app_sort_asc);
        idx.sort_by(|&x, &y| {
            let (a, b) = (&self.apps[x], &self.apps[y]);
            let o = match sort {
                AppSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                AppSort::Publisher => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
                AppSort::Size => a.size.cmp(&b.size),
                AppSort::Date => a.date_key.cmp(&b.date_key),
            };
            if asc { o } else { o.reverse() }
        });
        let total_size: u64 = idx.iter().map(|&i| self.apps[i].size).sum();
        ui.label(
            RichText::new(format!("{} ứng dụng • tổng {}", idx.len(), fmt_size(total_size))).weak(),
        );
        ui.add_space(4.0);

        let mut sort_v = self.app_sort;
        let mut asc_v = self.app_sort_asc;
        let mut uninstall: Option<usize> = None;
        let mut reveal_idx: Option<usize> = None;
        let busy = self.uninstall_job.is_some();
        let avail = ui.available_height();
        let apps = &self.apps;
        ui.push_id("apps_table", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(220.0).clip(true))
                .column(Column::initial(180.0).at_least(80.0).clip(true).resizable(true))
                .column(Column::initial(110.0).at_least(60.0).clip(true).resizable(true))
                .column(Column::exact(90.0))
                .column(Column::exact(95.0))
                .column(Column::exact(75.0))
                .column(Column::exact(110.0))
                .min_scrolled_height(0.0)
                .max_scroll_height(avail)
                .header(28.0, |mut h| {
                    h.col(|ui| sort_header(ui, "Tên ứng dụng", AppSort::Name, &mut sort_v, &mut asc_v));
                    h.col(|ui| sort_header(ui, "Nhà phát hành", AppSort::Publisher, &mut sort_v, &mut asc_v));
                    h.col(|ui| { ui.strong("Phiên bản"); });
                    h.col(|ui| sort_header(ui, "Dung lượng", AppSort::Size, &mut sort_v, &mut asc_v));
                    h.col(|ui| sort_header(ui, "Ngày cài", AppSort::Date, &mut sort_v, &mut asc_v));
                    h.col(|ui| { ui.strong("Loại"); });
                    h.col(|ui| { ui.strong("Thao tác"); });
                })
                .body(|body| {
                    body.rows(ROW_H, idx.len(), |mut row| {
                        let i = idx[row.index()];
                        let a = &apps[i];
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&a.name).strong()).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(&a.publisher).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&a.version).weak()).truncate());
                        });
                        row.col(|ui| {
                            ui.label(if a.size > 0 { fmt_size(a.size) } else { "—".into() });
                        });
                        row.col(|ui| {
                            ui.label(a.date_text());
                        });
                        row.col(|ui| {
                            ui.label(match a.kind {
                                AppKind::Desktop => "Desktop",
                                AppKind::Store => "Store",
                            });
                        });
                        row.col(|ui| {
                            let resp = ui.add_enabled(
                                a.can_uninstall && !busy,
                                colored_button("Gỡ", DANGER).small(),
                            );
                            if resp.clicked() {
                                uninstall = Some(i);
                            }
                            if !a.location.is_empty()
                                && ui.small_button("📂").on_hover_text("Mở thư mục cài đặt").clicked()
                            {
                                reveal_idx = Some(i);
                            }
                        });
                    });
                });
        });
        self.app_sort = sort_v;
        self.app_sort_asc = asc_v;
        if let Some(i) = uninstall {
            self.confirm = Some(Confirm::Uninstall(self.apps[i].clone()));
        }
        if let Some(i) = reveal_idx {
            reveal(&PathBuf::from(&self.apps[i].location));
        }
    }

    fn ui_leftover_window(&mut self, ctx: &egui::Context) {
        if !self.leftover_open {
            return;
        }
        let mut open = true;
        let mut delete = false;
        let deleting = self.leftover_del_job.is_some();
        egui::Window::new("Phần sót lại sau khi gỡ")
            .id(egui::Id::new("leftover_window"))
            .open(&mut open)
            .default_size([760.0, 380.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "ezClean tìm thấy các thư mục có thể còn sót lại của \"{}\". Hãy kiểm tra kỹ trước khi xoá:",
                    self.leftover_for
                ));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for l in self.leftovers.iter_mut() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut l.selected, "");
                            ui.add_sized([80.0, 22.0], egui::Label::new(fmt_size(l.size)));
                            if ui.small_button("📂").on_hover_text("Mở thư mục").clicked() {
                                reveal(&l.path);
                            }
                            ui.add(egui::Label::new(l.path.to_string_lossy()).truncate());
                        });
                    }
                });
                ui.add_space(8.0);
                let any = self.leftovers.iter().any(|l| l.selected);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(any && !deleting, colored_button("🗑 Xoá mục đã chọn", DANGER))
                        .clicked()
                    {
                        delete = true;
                    }
                    if deleting {
                        ui.spinner();
                    }
                });
            });
        if delete {
            self.confirm = Some(Confirm::DeleteLeftovers);
        }
        if !open {
            self.leftover_open = false;
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Khởi động
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_startup(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_header(
            ui,
            "Khởi động cùng Windows",
            "Bật/tắt giống Task Manager – không xoá gì, có thể bật lại bất cứ lúc nào.",
        );
        ui.horizontal(|ui| {
            if ui.add_enabled(self.startup_job.is_none(), egui::Button::new("🔄 Làm mới")).clicked() {
                self.start_startup(&ctx);
            }
            if self.startup_job.is_some() || self.action_job.is_some() {
                ui.spinner();
            }
            let en = self.startup.iter().filter(|s| s.enabled).count();
            ui.label(RichText::new(format!("{en} / {} mục đang bật", self.startup.len())).weak());
        });
        ui.add_space(6.0);
        self.admin_notice(ui, "Mục \"toàn máy\" cần quyền Admin để bật/tắt.");

        let mut toggle: Option<(usize, bool)> = None;
        let mut reveal_p: Option<PathBuf> = None;
        let busy = self.action_job.is_some();
        let admin = self.admin;
        let avail = ui.available_height();
        let items = &self.startup;
        ui.push_id("startup_table", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(50.0))
                .column(Column::initial(220.0).at_least(120.0).clip(true).resizable(true))
                .column(Column::remainder().at_least(200.0).clip(true))
                .column(Column::exact(200.0).clip(true))
                .column(Column::exact(40.0))
                .min_scrolled_height(0.0)
                .max_scroll_height(avail)
                .header(28.0, |mut h| {
                    h.col(|ui| { ui.strong("Bật"); });
                    h.col(|ui| { ui.strong("Tên"); });
                    h.col(|ui| { ui.strong("Lệnh chạy"); });
                    h.col(|ui| { ui.strong("Vị trí"); });
                    h.col(|_| {});
                })
                .body(|body| {
                    body.rows(ROW_H, items.len(), |mut row| {
                        let i = row.index();
                        let it = &items[i];
                        row.col(|ui| {
                            let mut en = it.enabled;
                            let can = !busy && (admin || !it.machine);
                            if ui.add_enabled(can, egui::Checkbox::new(&mut en, "")).changed() {
                                toggle = Some((i, en));
                            }
                        });
                        row.col(|ui| {
                            let t = RichText::new(&it.name).strong();
                            ui.add(egui::Label::new(if it.enabled { t } else { t.weak() }).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&it.command).weak()).truncate());
                        });
                        row.col(|ui| {
                            ui.label(it.location);
                        });
                        row.col(|ui| {
                            if let Some(t) = &it.target {
                                if ui.small_button("📂").on_hover_text("Mở vị trí file").clicked() {
                                    reveal_p = Some(t.clone());
                                }
                            }
                        });
                    });
                });
        });
        if let Some((i, en)) = toggle {
            let item = self.startup[i].clone();
            self.startup[i].enabled = en;
            self.start_action(&ctx, After::Startup, move || startup::set_enabled(&item, en));
        }
        if let Some(p) = reveal_p {
            reveal(&p);
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Tiến trình
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_processes(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_header(
            ui,
            "Tiến trình & ứng dụng chạy ngầm",
            "Gộp theo tên ứng dụng. \"Chạy ngầm\" = đang chạy nhưng không có cửa sổ nào hiển thị.",
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.proc_search)
                    .hint_text("🔍 Tìm tiến trình...")
                    .desired_width(240.0),
            );
            ui.checkbox(&mut self.proc_bg_only, "Chỉ hiện app chạy ngầm");
            ui.checkbox(&mut self.proc_auto, "Tự làm mới (3 giây)");
            if ui.add_enabled(self.proc_job.is_none(), egui::Button::new("🔄 Làm mới")).clicked() {
                self.start_procs(&ctx);
            }
        });
        let total: usize = self.procs.iter().map(|g| g.pids.len()).sum();
        let bg = self.procs.iter().filter(|g| g.is_background()).count();
        let mem: u64 = self.procs.iter().map(|g| g.memory).sum();
        ui.label(
            RichText::new(format!(
                "{total} tiến trình • {} ứng dụng • {bg} chạy ngầm • RAM dùng {}",
                self.procs.len(),
                fmt_size(mem)
            ))
            .weak(),
        );
        ui.add_space(4.0);

        let q = self.proc_search.to_lowercase();
        let idx: Vec<usize> = (0..self.procs.len())
            .filter(|&i| {
                let g = &self.procs[i];
                (!self.proc_bg_only || g.is_background())
                    && (q.is_empty() || g.name.to_lowercase().contains(&q))
            })
            .collect();

        let mut kill: Option<usize> = None;
        let mut reveal_p: Option<PathBuf> = None;
        let avail = ui.available_height();
        let procs = &self.procs;
        ui.push_id("proc_table", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(220.0).at_least(120.0).clip(true).resizable(true))
                .column(Column::exact(45.0))
                .column(Column::exact(90.0))
                .column(Column::exact(65.0))
                .column(Column::exact(130.0))
                .column(Column::remainder().at_least(150.0).clip(true))
                .column(Column::exact(120.0))
                .min_scrolled_height(0.0)
                .max_scroll_height(avail)
                .header(28.0, |mut h| {
                    h.col(|ui| { ui.strong("Tên"); });
                    h.col(|ui| { ui.strong("SL"); });
                    h.col(|ui| { ui.strong("RAM"); });
                    h.col(|ui| { ui.strong("CPU"); });
                    h.col(|ui| { ui.strong("Loại"); });
                    h.col(|ui| { ui.strong("Đường dẫn"); });
                    h.col(|ui| { ui.strong("Thao tác"); });
                })
                .body(|body| {
                    body.rows(ROW_H, idx.len(), |mut row| {
                        let i = idx[row.index()];
                        let g = &procs[i];
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&g.name).strong()).truncate());
                        });
                        row.col(|ui| {
                            ui.label(g.pids.len().to_string());
                        });
                        row.col(|ui| {
                            ui.label(fmt_size(g.memory));
                        });
                        row.col(|ui| {
                            ui.label(format!("{:.1}%", g.cpu));
                        });
                        row.col(|ui| {
                            if g.critical {
                                ui.label(RichText::new("🛡 Hệ thống").weak());
                            } else if g.has_window {
                                ui.label("🖥 Có cửa sổ");
                            } else if g.system {
                                ui.label(RichText::new("⚙ Nền Windows").weak());
                            } else {
                                ui.label(RichText::new("👻 Chạy ngầm").color(WARN));
                            }
                        });
                        row.col(|ui| {
                            let p = g.exe.as_ref().map(|e| e.display().to_string()).unwrap_or_else(|| "—".into());
                            ui.add(egui::Label::new(RichText::new(p).weak()).truncate());
                        });
                        row.col(|ui| {
                            if ui
                                .add_enabled(!g.critical, colored_button("Kết thúc", DANGER).small())
                                .on_disabled_hover_text("Tiến trình quan trọng của Windows")
                                .clicked()
                            {
                                kill = Some(i);
                            }
                            if let Some(e) = &g.exe {
                                if ui.small_button("📂").on_hover_text("Mở vị trí file").clicked() {
                                    reveal_p = Some(e.clone());
                                }
                            }
                        });
                    });
                });
        });
        if let Some(i) = kill {
            self.confirm = Some(Confirm::Kill(self.procs[i].clone()));
        }
        if let Some(p) = reveal_p {
            reveal(&p);
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Dịch vụ
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_services(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_header(
            ui,
            "Dịch vụ Windows (Services)",
            "Mặc định chỉ hiện dịch vụ của ứng dụng bên thứ ba. Đổi sang \"Thủ công\" để dịch vụ chỉ chạy khi cần.",
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.svc_search)
                    .hint_text("🔍 Tìm dịch vụ...")
                    .desired_width(240.0),
            );
            ui.checkbox(&mut self.svc_show_windows, "Hiện cả dịch vụ của Windows");
            if ui.add_enabled(self.svc_job.is_none(), egui::Button::new("🔄 Làm mới")).clicked() {
                self.start_services(&ctx);
            }
            if self.svc_job.is_some() || self.action_job.is_some() {
                ui.spinner();
            }
        });
        ui.add_space(6.0);
        self.admin_notice(ui, "Cần quyền Admin để dừng/chạy hoặc đổi kiểu khởi động dịch vụ.");

        let list = match &self.services {
            Ok(l) => l,
            Err(e) => {
                let e = e.clone();
                notice_frame(ui, DANGER, |ui| {
                    ui.label(format!("Không đọc được danh sách dịch vụ: {e}"));
                });
                return;
            }
        };
        let q = self.svc_search.to_lowercase();
        let idx: Vec<usize> = (0..list.len())
            .filter(|&i| {
                let s = &list[i];
                (self.svc_show_windows || !s.is_windows)
                    && (q.is_empty()
                        || s.display_name.to_lowercase().contains(&q)
                        || s.name.to_lowercase().contains(&q))
            })
            .collect();
        ui.label(RichText::new(format!("{} dịch vụ", idx.len())).weak());

        let mut new_mode: Option<(usize, &'static str, &'static str)> = None;
        let mut start_stop: Option<(usize, bool)> = None;
        let can = self.admin && self.action_job.is_none();
        let avail = ui.available_height();
        ui.push_id("svc_table", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(260.0).at_least(140.0).clip(true).resizable(true))
                .column(Column::exact(110.0))
                .column(Column::exact(140.0))
                .column(Column::remainder().at_least(150.0).clip(true))
                .column(Column::exact(80.0))
                .min_scrolled_height(0.0)
                .max_scroll_height(avail)
                .header(28.0, |mut h| {
                    h.col(|ui| { ui.strong("Dịch vụ"); });
                    h.col(|ui| { ui.strong("Trạng thái"); });
                    h.col(|ui| { ui.strong("Kiểu khởi động"); });
                    h.col(|ui| { ui.strong("Đường dẫn"); });
                    h.col(|ui| { ui.strong("Thao tác"); });
                })
                .body(|body| {
                    body.rows(ROW_H, idx.len(), |mut row| {
                        let i = idx[row.index()];
                        let s = &list[i];
                        row.col(|ui| {
                            let r = ui.add(egui::Label::new(RichText::new(&s.display_name).strong()).truncate());
                            r.on_hover_text(format!("{}\n\n{}", s.name, s.description));
                        });
                        row.col(|ui| {
                            let t = RichText::new(s.state_text());
                            ui.label(if s.state == "Running" { t.color(ACCENT) } else { t.weak() });
                        });
                        row.col(|ui| {
                            let changeable = matches!(s.start_mode.as_str(), "Auto" | "Manual" | "Disabled");
                            ui.add_enabled_ui(can && changeable, |ui| {
                                egui::ComboBox::from_id_salt(("svc_mode", i))
                                    .width(120.0)
                                    .selected_text(s.mode_text())
                                    .show_ui(ui, |ui| {
                                        for (val, cur, label) in [
                                            ("Automatic", "Auto", "Tự động"),
                                            ("Manual", "Manual", "Thủ công"),
                                            ("Disabled", "Disabled", "Vô hiệu hoá"),
                                        ] {
                                            if ui.selectable_label(s.start_mode == cur, label).clicked()
                                                && s.start_mode != cur
                                            {
                                                new_mode = Some((i, val, label));
                                            }
                                        }
                                    });
                            });
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&s.path_name).weak()).truncate());
                        });
                        row.col(|ui| {
                            if s.state == "Running" {
                                if ui.add_enabled(can, egui::Button::new("⏹ Dừng").small()).clicked() {
                                    start_stop = Some((i, false));
                                }
                            } else if s.start_mode != "Disabled"
                                && ui.add_enabled(can, egui::Button::new("▶ Chạy").small()).clicked()
                            {
                                start_stop = Some((i, true));
                            }
                        });
                    });
                });
        });
        if let Some((i, mode, label)) = new_mode {
            let s = &list[i];
            self.confirm = Some(Confirm::ServiceMode {
                name: s.name.clone(),
                display: s.display_name.clone(),
                mode,
                label,
            });
        }
        if let Some((i, start)) = start_stop {
            let name = list[i].name.clone();
            let display = list[i].display_name.clone();
            if start {
                self.start_action(&ctx, After::Services, move || services::start(&name));
            } else {
                self.confirm = Some(Confirm::ServiceStop { name, display });
            }
        }
    }
}

// ----------------------------------------------------------------------
// Tab: Tác vụ hẹn giờ
// ----------------------------------------------------------------------

impl EzCleanApp {
    fn ui_tasks(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        page_header(
            ui,
            "Tác vụ hẹn giờ (Task Scheduler)",
            "Nhiều ứng dụng dùng tác vụ hẹn giờ để tự cập nhật hoặc chạy ngầm. Tắt đi không xoá tác vụ, có thể bật lại.",
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.task_search)
                    .hint_text("🔍 Tìm tác vụ...")
                    .desired_width(240.0),
            );
            ui.checkbox(&mut self.task_show_ms, "Hiện cả tác vụ của Microsoft");
            if ui.add_enabled(self.task_job.is_none(), egui::Button::new("🔄 Làm mới")).clicked() {
                self.start_tasks(&ctx);
            }
            if self.task_job.is_some() || self.action_job.is_some() {
                ui.spinner();
            }
        });
        ui.add_space(6.0);
        self.admin_notice(ui, "Một số tác vụ (tạo bởi hệ thống/trình cài đặt) cần quyền Admin để bật/tắt.");

        let list = match &self.tasks {
            Ok(l) => l,
            Err(e) => {
                let e = e.clone();
                notice_frame(ui, DANGER, |ui| {
                    ui.label(format!("Không đọc được danh sách tác vụ: {e}"));
                });
                return;
            }
        };
        let q = self.task_search.to_lowercase();
        let idx: Vec<usize> = (0..list.len())
            .filter(|&i| {
                let t = &list[i];
                (self.task_show_ms || !t.is_microsoft())
                    && (q.is_empty()
                        || t.task_name.to_lowercase().contains(&q)
                        || t.action.to_lowercase().contains(&q))
            })
            .collect();
        ui.label(RichText::new(format!("{} tác vụ", idx.len())).weak());

        let mut toggle: Option<(usize, bool)> = None;
        let busy = self.action_job.is_some();
        let avail = ui.available_height();
        ui.push_id("task_table", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(50.0))
                .column(Column::initial(240.0).at_least(120.0).clip(true).resizable(true))
                .column(Column::initial(160.0).at_least(60.0).clip(true).resizable(true))
                .column(Column::exact(95.0))
                .column(Column::initial(140.0).at_least(60.0).clip(true).resizable(true))
                .column(Column::remainder().at_least(150.0).clip(true))
                .min_scrolled_height(0.0)
                .max_scroll_height(avail)
                .header(28.0, |mut h| {
                    h.col(|ui| { ui.strong("Bật"); });
                    h.col(|ui| { ui.strong("Tên tác vụ"); });
                    h.col(|ui| { ui.strong("Thư mục"); });
                    h.col(|ui| { ui.strong("Trạng thái"); });
                    h.col(|ui| { ui.strong("Tác giả"); });
                    h.col(|ui| { ui.strong("Lệnh chạy"); });
                })
                .body(|body| {
                    body.rows(ROW_H, idx.len(), |mut row| {
                        let i = idx[row.index()];
                        let t = &list[i];
                        row.col(|ui| {
                            let mut en = t.enabled();
                            if ui.add_enabled(!busy, egui::Checkbox::new(&mut en, "")).changed() {
                                toggle = Some((i, en));
                            }
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&t.task_name).strong()).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&t.task_path).weak()).truncate());
                        });
                        row.col(|ui| {
                            let r = RichText::new(t.state_text());
                            ui.label(if t.enabled() { r } else { r.weak() });
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(&t.author).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&t.action).weak()).truncate());
                        });
                    });
                });
        });
        if let Some((i, en)) = toggle {
            let task = list[i].clone();
            self.start_action(&ctx, After::Tasks, move || tasks::set_enabled(&task, en));
        }
    }
}

// ----------------------------------------------------------------------
// Widget & tiện ích giao diện
// ----------------------------------------------------------------------

fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.heading(RichText::new(title).strong());
    ui.label(RichText::new(subtitle).weak());
    ui.add_space(10.0);
}

fn colored_button(text: &str, color: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(Color32::WHITE).strong()).fill(color)
}

fn notice_frame(ui: &mut egui::Ui, color: Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.6)))
        .rounding(6.0)
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(add);
        });
}

fn card(
    ui: &mut egui::Ui,
    width: f32,
    c: &CardSpec,
) -> egui::Response {
    const CARD_H: f32 = 128.0;
    const PAD: f32 = 14.0;
    let clickable = c.goto.is_some();
    let sense = if clickable { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, CARD_H), sense);
    let hovered = clickable && resp.hovered();
    let stroke = if hovered {
        Stroke::new(1.5_f32, ACCENT)
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    let fill = if hovered { ACCENT.gamma_multiply(0.06) } else { ui.visuals().faint_bg_color };
    ui.painter().rect(rect, 10.0, fill, stroke);

    let inner = rect.shrink(PAD);
    let builder = egui::UiBuilder::new()
        .max_rect(inner)
        .layout(Layout::top_down(Align::Min));
    // Khung con vẽ trong vùng thẻ đã cấp, không chiếm thêm chỗ ở hàng cha.
    let mut child = ui.new_child(builder);
    {
        let ui = &mut child;
        ui.set_clip_rect(inner.intersect(ui.clip_rect()));
        ui.horizontal(|ui| {
            ui.label(RichText::new(c.icon).size(16.0));
            ui.add(egui::Label::new(RichText::new(&c.title).strong()).truncate());
        });
        ui.add_space(2.0);
        if c.loading {
            ui.horizontal(|ui| {
                ui.set_min_height(32.0);
                ui.spinner();
                ui.label(RichText::new("Đang quét...").weak());
            });
        } else {
            ui.add(egui::Label::new(RichText::new(&c.value).size(24.0).strong().color(ACCENT)).truncate());
        }
        match c.frac {
            Some(f) => {
                let color = if f > 0.9 { DANGER } else if f > 0.75 { WARN } else { ACCENT };
                ui.add(egui::ProgressBar::new(f.clamp(0.0, 1.0)).desired_height(6.0).fill(color));
            }
            None => ui.add_space(6.0),
        }
        ui.add(egui::Label::new(RichText::new(&c.sub).small().weak()).truncate());
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

struct CardSpec {
    icon: &'static str,
    title: String,
    value: String,
    sub: String,
    loading: bool,
    frac: Option<f32>,
    goto: Option<Tab>,
}

/// Lưới thẻ tự chia cột theo chiều rộng cửa sổ, thẻ giãn đều cho kín hàng.
fn card_grid(ui: &mut egui::Ui, cards: &[CardSpec]) -> Option<Tab> {
    const GAP: f32 = 12.0;
    const MIN_W: f32 = 230.0;
    let avail = ui.available_width();
    let cols = (((avail + GAP) / (MIN_W + GAP)).floor() as usize).max(1);
    let w = ((avail - GAP * (cols as f32 - 1.0)) / cols as f32).floor();
    let mut goto = None;
    for row in cards.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for c in row {
                if card(ui, w, c).clicked() {
                    goto = c.goto;
                }
            }
        });
        ui.add_space(GAP);
    }
    goto
}

/// Mục menu bên trái: căn trái, icon thẳng cột, nền xanh khi chọn.
fn nav_item(ui: &mut egui::Ui, selected: bool, icon: &str, label: &str) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 38.0), egui::Sense::click());
    let hovered = resp.hovered();
    let (bg, fg) = if selected {
        (ACCENT, Color32::WHITE)
    } else if hovered {
        (ACCENT.gamma_multiply(0.10), ui.visuals().strong_text_color())
    } else {
        (Color32::TRANSPARENT, ui.visuals().text_color())
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, bg);
    let font = egui::FontId::proportional(15.5);
    let y = rect.center().y;
    painter.text(
        egui::pos2(rect.left() + 26.0, y),
        egui::Align2::CENTER_CENTER,
        icon,
        font.clone(),
        fg,
    );
    painter.text(
        egui::pos2(rect.left() + 48.0, y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn section_title(ui: &mut egui::Ui, icon: &str, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icon).size(16.0));
        ui.label(RichText::new(text).strong().size(16.0));
    });
    ui.add_space(4.0);
}

fn sort_header(ui: &mut egui::Ui, label: &str, key: AppSort, sort: &mut AppSort, asc: &mut bool) {
    let arrow = if *sort == key { if *asc { " ▲" } else { " ▼" } } else { "" };
    let r = ui.add(
        egui::Label::new(RichText::new(format!("{label}{arrow}")).strong()).sense(egui::Sense::click()),
    );
    if r.clicked() {
        if *sort == key {
            *asc = !*asc;
        } else {
            *sort = key;
            *asc = !matches!(key, AppSort::Size | AppSort::Date);
        }
    }
}

fn read_disks() -> Vec<DiskInfo> {
    sysmon::disks()
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = windows_dir().join("Fonts");
    // Segoe UI hỗ trợ đầy đủ tiếng Việt.
    if let Ok(bytes) = std::fs::read(dir.join("segoeui.ttf")) {
        fonts
            .font_data
            .insert("segoe".into(), egui::FontData::from_owned(bytes));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".into());
    }
    // Segoe UI Symbol làm font dự phòng cho ký hiệu.
    if let Ok(bytes) = std::fs::read(dir.join("seguisym.ttf")) {
        fonts
            .font_data
            .insert("segoe_sym".into(), egui::FontData::from_owned(bytes));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("segoe_sym".into());
    }
    if let Ok(bytes) = std::fs::read(dir.join("consola.ttf")) {
        fonts
            .font_data
            .insert("consolas".into(), egui::FontData::from_owned(bytes));
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".into());
    }
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    let mut style = (*ctx.style()).clone();
    use egui::{FontFamily::Proportional, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Heading, FontId::new(23.0, Proportional)),
        (TextStyle::Body, FontId::new(14.5, Proportional)),
        (TextStyle::Button, FontId::new(14.5, Proportional)),
        (TextStyle::Small, FontId::new(12.0, Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, egui::FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.hyperlink_color = ACCENT;
    style.visuals.panel_fill = Color32::from_rgb(248, 250, 250);
    style.visuals.faint_bg_color = Color32::from_rgb(240, 245, 244);
    for w in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        w.rounding = egui::Rounding::same(6.0);
    }
    ctx.set_style(style);
}
