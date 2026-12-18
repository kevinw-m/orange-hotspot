use crate::autostart;
use crate::guard::{GuardAction, GuardNotice};
use crate::hotspot::{HotspotCommand, HotspotEvent, OperationNotice};
use crate::model::{AppTheme, BandPreference, DeviceBook, DeviceMemory, HotspotSnapshot, Settings};
use crate::platform;
use crate::share::{self, ShareRuntime};
use crate::storage::{random_password, Store};
use crate::tray::{AppTray, TrayCommand};
use crate::updater::{self, UpdateInfo};
use eframe::egui::{
    self, Align, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Frame, Id, Layout,
    Margin, Order, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle,
    Vec2,
};
use qrcode::{EcLevel, QrCode};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const LICENSE_TEXT: &str = include_str!("../LICENSE");

#[derive(Clone, Copy)]
enum PaletteToken {
    Accent,
    AccentDark,
    AccentSoft,
    Ink,
    Muted,
    Paper,
    Surface,
    Line,
    Green,
    GreenSoft,
    Red,
    RedSoft,
    Dark,
    Purple,
    Cyan,
    TopBar,
    SurfaceAlt,
    SurfaceMuted,
    BorderStrong,
    Selection,
    WidgetInactive,
    WidgetActive,
    InfoBorder,
    ErrorBorder,
    NodeInactive,
    SecondaryButton,
}

#[derive(Clone, Copy)]
struct PaletteColor(PaletteToken);

#[derive(Clone, Copy)]
struct Palette {
    accent: Color32,
    accent_dark: Color32,
    accent_soft: Color32,
    ink: Color32,
    muted: Color32,
    paper: Color32,
    surface: Color32,
    line: Color32,
    green: Color32,
    green_soft: Color32,
    red: Color32,
    red_soft: Color32,
    dark: Color32,
    purple: Color32,
    cyan: Color32,
    top_bar: Color32,
    surface_alt: Color32,
    surface_muted: Color32,
    border_strong: Color32,
    selection: Color32,
    widget_inactive: Color32,
    widget_active: Color32,
    info_border: Color32,
    error_border: Color32,
    node_inactive: Color32,
    secondary_button: Color32,
}

const LIGHT_PALETTE: Palette = Palette {
    accent: Color32::from_rgb(22, 119, 210),
    accent_dark: Color32::from_rgb(12, 92, 168),
    accent_soft: Color32::from_rgb(232, 243, 255),
    ink: Color32::from_rgb(31, 41, 55),
    muted: Color32::from_rgb(102, 112, 133),
    paper: Color32::from_rgb(243, 246, 250),
    surface: Color32::from_rgb(255, 255, 255),
    line: Color32::from_rgb(221, 228, 237),
    green: Color32::from_rgb(20, 132, 93),
    green_soft: Color32::from_rgb(231, 245, 239),
    red: Color32::from_rgb(196, 60, 60),
    red_soft: Color32::from_rgb(253, 235, 236),
    dark: Color32::from_rgb(31, 41, 55),
    purple: Color32::from_rgb(105, 82, 190),
    cyan: Color32::from_rgb(17, 139, 171),
    top_bar: Color32::from_rgb(249, 251, 253),
    surface_alt: Color32::from_rgb(246, 249, 252),
    surface_muted: Color32::from_rgb(240, 243, 247),
    border_strong: Color32::from_rgb(229, 235, 242),
    selection: Color32::from_rgb(205, 229, 251),
    widget_inactive: Color32::from_rgb(247, 249, 252),
    widget_active: Color32::from_rgb(211, 232, 251),
    info_border: Color32::from_rgb(193, 220, 248),
    error_border: Color32::from_rgb(240, 190, 192),
    node_inactive: Color32::from_rgb(241, 244, 248),
    secondary_button: Color32::from_rgb(244, 247, 251),
};

const DARK_PALETTE: Palette = Palette {
    accent: Color32::from_rgb(77, 163, 255),
    accent_dark: Color32::from_rgb(126, 190, 255),
    accent_soft: Color32::from_rgb(23, 43, 66),
    ink: Color32::from_rgb(230, 237, 245),
    muted: Color32::from_rgb(148, 163, 184),
    paper: Color32::from_rgb(11, 17, 27),
    surface: Color32::from_rgb(21, 30, 43),
    line: Color32::from_rgb(42, 54, 70),
    green: Color32::from_rgb(70, 194, 141),
    green_soft: Color32::from_rgb(21, 51, 40),
    red: Color32::from_rgb(248, 113, 113),
    red_soft: Color32::from_rgb(58, 29, 34),
    dark: Color32::from_rgb(8, 13, 22),
    purple: Color32::from_rgb(167, 139, 250),
    cyan: Color32::from_rgb(56, 189, 248),
    top_bar: Color32::from_rgb(16, 24, 36),
    surface_alt: Color32::from_rgb(24, 35, 50),
    surface_muted: Color32::from_rgb(38, 49, 66),
    border_strong: Color32::from_rgb(51, 65, 85),
    selection: Color32::from_rgb(36, 72, 102),
    widget_inactive: Color32::from_rgb(25, 36, 52),
    widget_active: Color32::from_rgb(35, 67, 96),
    info_border: Color32::from_rgb(38, 83, 126),
    error_border: Color32::from_rgb(111, 48, 55),
    node_inactive: Color32::from_rgb(37, 49, 66),
    secondary_button: Color32::from_rgb(35, 47, 63),
};

static ACTIVE_DARK: AtomicBool = AtomicBool::new(false);

const ORANGE: PaletteColor = PaletteColor(PaletteToken::Accent);
const ORANGE_DARK: PaletteColor = PaletteColor(PaletteToken::AccentDark);
const ORANGE_SOFT: PaletteColor = PaletteColor(PaletteToken::AccentSoft);
const INK: PaletteColor = PaletteColor(PaletteToken::Ink);
const MUTED: PaletteColor = PaletteColor(PaletteToken::Muted);
const PAPER: PaletteColor = PaletteColor(PaletteToken::Paper);
const WHITE: PaletteColor = PaletteColor(PaletteToken::Surface);
const LINE: PaletteColor = PaletteColor(PaletteToken::Line);
const GREEN: PaletteColor = PaletteColor(PaletteToken::Green);
const GREEN_SOFT: PaletteColor = PaletteColor(PaletteToken::GreenSoft);
const RED: PaletteColor = PaletteColor(PaletteToken::Red);
const RED_SOFT: PaletteColor = PaletteColor(PaletteToken::RedSoft);
const DARK_CARD: PaletteColor = PaletteColor(PaletteToken::Dark);
const PURPLE: PaletteColor = PaletteColor(PaletteToken::Purple);
const CYAN: PaletteColor = PaletteColor(PaletteToken::Cyan);
const TOP_BAR: PaletteColor = PaletteColor(PaletteToken::TopBar);
const SURFACE_ALT: PaletteColor = PaletteColor(PaletteToken::SurfaceAlt);
const SURFACE_MUTED: PaletteColor = PaletteColor(PaletteToken::SurfaceMuted);
const BORDER_STRONG: PaletteColor = PaletteColor(PaletteToken::BorderStrong);
const SELECTION: PaletteColor = PaletteColor(PaletteToken::Selection);
const WIDGET_INACTIVE: PaletteColor = PaletteColor(PaletteToken::WidgetInactive);
const WIDGET_ACTIVE: PaletteColor = PaletteColor(PaletteToken::WidgetActive);
const INFO_BORDER: PaletteColor = PaletteColor(PaletteToken::InfoBorder);
const ERROR_BORDER: PaletteColor = PaletteColor(PaletteToken::ErrorBorder);
const NODE_INACTIVE: PaletteColor = PaletteColor(PaletteToken::NodeInactive);
const SECONDARY_BUTTON: PaletteColor = PaletteColor(PaletteToken::SecondaryButton);

fn active_palette() -> Palette {
    if ACTIVE_DARK.load(Ordering::Relaxed) {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

fn set_active_dark(dark: bool) {
    ACTIVE_DARK.store(dark, Ordering::Relaxed);
}

impl From<PaletteColor> for Color32 {
    fn from(color: PaletteColor) -> Self {
        let palette = active_palette();
        match color.0 {
            PaletteToken::Accent => palette.accent,
            PaletteToken::AccentDark => palette.accent_dark,
            PaletteToken::AccentSoft => palette.accent_soft,
            PaletteToken::Ink => palette.ink,
            PaletteToken::Muted => palette.muted,
            PaletteToken::Paper => palette.paper,
            PaletteToken::Surface => palette.surface,
            PaletteToken::Line => palette.line,
            PaletteToken::Green => palette.green,
            PaletteToken::GreenSoft => palette.green_soft,
            PaletteToken::Red => palette.red,
            PaletteToken::RedSoft => palette.red_soft,
            PaletteToken::Dark => palette.dark,
            PaletteToken::Purple => palette.purple,
            PaletteToken::Cyan => palette.cyan,
            PaletteToken::TopBar => palette.top_bar,
            PaletteToken::SurfaceAlt => palette.surface_alt,
            PaletteToken::SurfaceMuted => palette.surface_muted,
            PaletteToken::BorderStrong => palette.border_strong,
            PaletteToken::Selection => palette.selection,
            PaletteToken::WidgetInactive => palette.widget_inactive,
            PaletteToken::WidgetActive => palette.widget_active,
            PaletteToken::InfoBorder => palette.info_border,
            PaletteToken::ErrorBorder => palette.error_border,
            PaletteToken::NodeInactive => palette.node_inactive,
            PaletteToken::SecondaryButton => palette.secondary_button,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Page {
    Home,
    Devices,
    Share,
    Settings,
    About,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => "热点概览",
            Self::Devices => "连接设备",
            Self::Share => "文件互传",
            Self::Settings => "功能设置",
            Self::About => "关于",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Home => "用 Windows 官方移动热点，把电脑网络分享给附近设备",
            Self::Devices => "查看当前连接，并为热点内的设备应用系统策略",
            Self::Share => "手机扫码即可上传或下载文件，无需安装 App",
            Self::Settings => "调整无线名称、密码、频段和自动关闭规则",
            Self::About => "版本、检查更新、开源仓库与许可证信息",
        }
    }
}

#[derive(Clone, Copy)]
enum ToastKind {
    Info,
    Success,
    Error,
}

struct Toast {
    message: String,
    kind: ToastKind,
    expires: Instant,
}

#[derive(Clone)]
struct DeviceDraft {
    alias: String,
    limit_mbps: f32,
}

enum UpdateState {
    Idle,
    Checking,
    Available(UpdateInfo),
    UpToDate(UpdateInfo),
    Error(String),
}

pub struct OrangeHotspotApp {
    page: Page,
    last_page: Page,
    scroll_top_frames: u8,
    store: Option<Store>,
    preview: bool,
    saved: Settings,
    draft: Settings,
    devices: DeviceBook,
    device_drafts: std::collections::HashMap<String, DeviceDraft>,
    snapshot: HotspotSnapshot,
    hotspot_ip: Option<String>,
    show_password: bool,
    hotspot_tx: Sender<HotspotCommand>,
    hotspot_rx: Receiver<HotspotEvent>,
    guard_tx: Sender<GuardAction>,
    guard_rx: Receiver<GuardNotice>,
    pending_hotspot: Option<String>,
    pending_guard: Option<(String, GuardAction)>,
    share: Arc<ShareRuntime>,
    share_server_error: Option<String>,
    zero_clients_since: Option<Instant>,
    toast: Option<Toast>,
    tray: Option<AppTray>,
    exit_requested: bool,
    update_tx: Sender<Result<UpdateInfo, String>>,
    update_rx: Receiver<Result<UpdateInfo, String>>,
    update_state: UpdateState,
    show_license_dialog: bool,
    show_third_party_dialog: bool,
    settings_apply_due: Option<Instant>,
    single_instance: Option<platform::SingleInstanceGuard>,
}

impl OrangeHotspotApp {
    /// 初始化设置、热点线程、文件服务与系统策略线程。
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        single_instance: Option<platform::SingleInstanceGuard>,
    ) -> Self {
        Self::build(cc, false, single_instance)
    }

    /// 使用本地模拟快照创建界面预览，不访问 WinRT 或系统策略。
    pub fn new_preview(
        cc: &eframe::CreationContext<'_>,
        single_instance: Option<platform::SingleInstanceGuard>,
    ) -> Self {
        Self::build(cc, true, single_instance)
    }

    fn build(
        cc: &eframe::CreationContext<'_>,
        preview: bool,
        mut single_instance: Option<platform::SingleInstanceGuard>,
    ) -> Self {
        configure_look(&cc.egui_ctx);
        if let Some(single_instance) = single_instance.as_mut() {
            single_instance.wake_on_activation(cc.egui_ctx.clone());
        }
        let store = Store::open().ok();
        let mut saved = store.as_ref().map(Store::load_settings).unwrap_or_default();
        if let Some(store) = &store {
            store.ensure_password(&mut saved);
            let _ = store.save_settings(&saved);
            let _ = store.save_password(&saved.hotspot.passphrase);
        } else {
            saved.hotspot.passphrase = random_password(12);
        }
        saved.max_upload_mb = saved.max_upload_mb.clamp(1, 4096);
        let devices = store.as_ref().map(Store::load_devices).unwrap_or_default();
        let mut draft = saved.clone();
        if preview {
            if let Ok(theme) = std::env::var("ORANGE_HOTSPOT_PREVIEW_THEME") {
                draft.theme = match theme.to_ascii_lowercase().as_str() {
                    "dark" => AppTheme::Dark,
                    "light" => AppTheme::Light,
                    _ => AppTheme::System,
                };
            }
        }
        sync_theme(&cc.egui_ctx, draft.theme);

        let share = Arc::new(ShareRuntime::new(
            saved.share_folder.clone(),
            saved.max_upload_mb,
        ));
        let share_server_error = if preview {
            share.set_port(saved.preferred_port);
            None
        } else {
            match share::choose_available_port(saved.preferred_port) {
                Ok(port) => {
                    share.set_port(port);
                    None
                }
                Err(error) => Some(format!("文件互传端口暂不可用：{error}")),
            }
        };

        let (hotspot_event_tx, hotspot_rx) = std::sync::mpsc::channel();
        let hotspot_tx = if preview {
            spawn_preview_hotspot(hotspot_event_tx, saved.hotspot.ssid.clone())
        } else {
            crate::hotspot::spawn_hotspot_worker(hotspot_event_tx)
        };
        let (guard_notice_tx, guard_rx) = std::sync::mpsc::channel();
        let guard_tx = crate::guard::spawn_guard_worker(guard_notice_tx);
        let (update_tx, update_rx) = std::sync::mpsc::channel();
        let tray = match AppTray::create(cc.egui_ctx.clone()) {
            Ok(tray) => Some(tray),
            Err(error) => {
                if let Some(store) = &store {
                    store.append_log(&format!("创建系统托盘失败: {error:#}"));
                }
                None
            }
        };

        let preview_page = if preview {
            match std::env::var("ORANGE_HOTSPOT_PREVIEW_PAGE")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "devices" => Page::Devices,
                "share" => Page::Share,
                "settings" => Page::Settings,
                "about" => Page::About,
                _ => Page::Home,
            }
        } else {
            Page::Home
        };
        let mut app = Self {
            page: preview_page,
            last_page: preview_page,
            scroll_top_frames: 12,
            store,
            preview,
            saved,
            draft,
            devices,
            device_drafts: std::collections::HashMap::new(),
            snapshot: HotspotSnapshot::default(),
            hotspot_ip: None,
            show_password: false,
            hotspot_tx,
            hotspot_rx,
            guard_tx,
            guard_rx,
            pending_hotspot: None,
            pending_guard: None,
            share,
            share_server_error,
            zero_clients_since: None,
            toast: None,
            tray,
            exit_requested: false,
            update_tx,
            update_rx,
            update_state: UpdateState::Idle,
            show_license_dialog: false,
            show_third_party_dialog: false,
            settings_apply_due: None,
            single_instance,
        };
        if preview {
            app.hotspot_ip = Some("192.168.137.1".into());
            if std::env::var_os("ORANGE_HOTSPOT_PREVIEW_SHARE").is_some() {
                app.share.set_enabled(true);
            }
            match std::env::var("ORANGE_HOTSPOT_PREVIEW_DIALOG")
                .unwrap_or_default()
                .as_str()
            {
                "license" => app.show_license_dialog = true,
                "third-party" => app.show_third_party_dialog = true,
                _ => {}
            }
            match std::env::var("ORANGE_HOTSPOT_PREVIEW_TOAST")
                .unwrap_or_default()
                .as_str()
            {
                "success" => app.notify("热点已启动", ToastKind::Success),
                "error" => app.notify("当前热点配置无法应用", ToastKind::Error),
                "info" => app.notify("设置已自动保存", ToastKind::Info),
                _ => {}
            }
            if let Some(toast) = &mut app.toast {
                toast.expires = Instant::now() + Duration::from_secs(60);
            }
        } else if app.saved.auto_start {
            app.send_hotspot(
                HotspotCommand::Start(app.saved.hotspot.clone()),
                "正在按设置启动热点…",
            );
        }
        if !preview {
            if let Ok(executable) = std::env::current_exe() {
                if let Err(error) = autostart::set_enabled(app.saved.launch_at_startup, &executable)
                {
                    app.notify(format!("同步开机启动设置失败：{error:#}"), ToastKind::Error);
                }
            }
        }
        app
    }

    fn notify(&mut self, message: impl Into<String>, kind: ToastKind) {
        let seconds = if matches!(kind, ToastKind::Error) {
            7
        } else {
            4
        };
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            expires: Instant::now() + Duration::from_secs(seconds),
        });
    }

    fn send_hotspot(&mut self, command: HotspotCommand, pending: &str) {
        match self.hotspot_tx.send(command) {
            Ok(()) => self.pending_hotspot = Some(pending.to_owned()),
            Err(_) => self.notify("热点控制线程已停止，请重启应用", ToastKind::Error),
        }
    }

    fn send_guard(&mut self, action: GuardAction, pending: &str) -> bool {
        if self.pending_guard.is_some() {
            self.notify("请先完成或取消当前的管理员授权窗口", ToastKind::Info);
            return false;
        }
        match self.guard_tx.send(action.clone()) {
            Ok(()) => {
                self.pending_guard = Some((pending.to_owned(), action));
                true
            }
            Err(_) => {
                self.notify("系统策略线程已停止，请重启应用", ToastKind::Error);
                false
            }
        }
    }

    fn poll_background_events(&mut self) {
        while let Ok(event) = self.hotspot_rx.try_recv() {
            match event {
                HotspotEvent::Snapshot(snapshot) => self.accept_snapshot(snapshot),
                HotspotEvent::Notice(notice) => self.accept_hotspot_notice(notice),
            }
        }
        while let Ok(notice) = self.guard_rx.try_recv() {
            self.pending_guard = None;
            match notice.result {
                Ok(()) => self.accept_guard_success(&notice.action),
                Err(error) => self.notify(
                    format!("{}失败：{error}", notice.action.label()),
                    ToastKind::Error,
                ),
            }
        }
        while let Ok(result) = self.update_rx.try_recv() {
            self.update_state = match result {
                Ok(info) if info.has_update => UpdateState::Available(info),
                Ok(info) => UpdateState::UpToDate(info),
                Err(error) => UpdateState::Error(error),
            };
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|toast| Instant::now() >= toast.expires)
        {
            self.toast = None;
        }
    }

    fn accept_hotspot_notice(&mut self, notice: OperationNotice) {
        self.pending_hotspot = None;
        if let Some(error) = notice.error {
            self.notify(format!("{}失败：{error}", notice.title), ToastKind::Error);
            if let Some(store) = &self.store {
                store.append_log(&format!("{}: {error}", notice.title));
            }
        } else {
            self.notify(notice.title, ToastKind::Success);
        }
    }

    fn accept_snapshot(&mut self, snapshot: HotspotSnapshot) {
        let previous_running = self.snapshot.running;
        if snapshot.running {
            let detected = platform::hotspot_ipv4();
            if detected.is_some() {
                self.hotspot_ip = detected;
            }
        } else {
            self.hotspot_ip = None;
        }

        let now = Instant::now();
        if snapshot.running && snapshot.clients.is_empty() {
            let since = *self.zero_clients_since.get_or_insert(now);
            let minutes = self.saved.auto_stop_minutes;
            if self.saved.auto_stop_enabled
                && minutes > 0
                && now.duration_since(since) >= Duration::from_secs(minutes.saturating_mul(60))
                && self.pending_hotspot.is_none()
            {
                self.zero_clients_since = Some(now);
                self.send_hotspot(
                    HotspotCommand::Stop,
                    "长时间没有设备连接，正在自动关闭热点…",
                );
            }
        } else {
            self.zero_clients_since = None;
        }
        if previous_running && !snapshot.running && self.share.is_enabled() {
            self.notify(
                "热点已关闭，文件互传页面暂时无法从手机访问",
                ToastKind::Info,
            );
        }
        self.snapshot = snapshot;
    }

    fn accept_guard_success(&mut self, action: &GuardAction) {
        match action {
            GuardAction::AllowShare { .. } => {
                let port = self.share.port();
                match share::start_server(self.share.clone(), port) {
                    Ok(()) => {
                        self.share_server_error = None;
                        self.share.set_enabled(true);
                        self.notify("文件互传已开启，请用手机扫描二维码", ToastKind::Success);
                    }
                    Err(error) => {
                        self.share_server_error =
                            Some(format!("文件互传服务未能监听端口 {port}：{error}"));
                        self.notify(format!("文件互传服务启动失败：{error}"), ToastKind::Error);
                        if self.guard_tx.send(GuardAction::RemoveShare).is_ok() {
                            self.pending_guard = Some((
                                "正在撤销未使用的文件互传防火墙规则…".into(),
                                GuardAction::RemoveShare,
                            ));
                        }
                    }
                }
            }
            GuardAction::RemoveShare => {
                self.share.set_enabled(false);
                self.notify("文件互传已关闭", ToastKind::Info);
            }
            GuardAction::SetBlock { ip, blocked } => {
                if let Some(memory) = self.devices.devices.get_mut(ip) {
                    memory.blocked = *blocked;
                } else {
                    self.devices.devices.insert(
                        ip.clone(),
                        DeviceMemory {
                            blocked: *blocked,
                            ..Default::default()
                        },
                    );
                }
                self.persist_devices();
                self.notify(
                    if *blocked {
                        "禁止策略已写入 Windows 活动防火墙"
                    } else {
                        "已解除该设备的禁止策略"
                    },
                    ToastKind::Success,
                );
            }
            GuardAction::SetLimit { ip, kbps } => {
                let entry = self.devices.devices.entry(ip.clone()).or_default();
                entry.limit_kbps = *kbps;
                self.persist_devices();
                self.notify(
                    if *kbps == 0 {
                        "已取消该设备的 QoS 限速"
                    } else {
                        "QoS 限速策略已写入 Windows 活动存储"
                    },
                    ToastKind::Success,
                );
            }
        }
    }

    fn persist_devices(&self) {
        if let Some(store) = &self.store {
            if let Err(error) = store.save_devices(&self.devices) {
                // 设备策略已由 Windows 生效；这里仅记录持久化失败，不覆盖界面状态。
                store.append_log(&format!("保存设备备注失败: {error:#}"));
            }
        }
    }

    fn toggle_hotspot(&mut self) {
        if self.pending_hotspot.is_some() {
            return;
        }
        if self.snapshot.running {
            self.send_hotspot(HotspotCommand::Stop, "正在关闭热点…");
        } else {
            match self.saved.hotspot.validate() {
                Ok(()) => {
                    self.send_hotspot(
                        HotspotCommand::Start(self.saved.hotspot.clone()),
                        "正在启动热点…",
                    );
                }
                Err(error) => self.notify(format!("请先修正热点设置：{error}"), ToastKind::Error),
            }
        }
    }

    fn schedule_settings_apply(&mut self) {
        self.settings_apply_due = Some(Instant::now() + Duration::from_millis(450));
    }

    fn apply_settings(&mut self, announce_success: bool) -> bool {
        self.settings_apply_due = None;
        if let Err(error) = self.draft.hotspot.validate() {
            self.notify(error, ToastKind::Error);
            return false;
        }
        if self.draft.share_folder.as_os_str().is_empty() {
            self.notify("共享目录不能为空", ToastKind::Error);
            return false;
        }
        if let Err(error) = std::fs::create_dir_all(&self.draft.share_folder) {
            self.notify(format!("无法创建共享目录：{error}"), ToastKind::Error);
            return false;
        }
        self.draft.max_upload_mb = self.draft.max_upload_mb.clamp(1, 4096);
        self.draft.auto_stop_minutes = self.draft.auto_stop_minutes.min(720);
        let changed_hotspot = self.draft.hotspot != self.saved.hotspot;
        if !self.preview {
            let Ok(executable) = std::env::current_exe() else {
                self.notify("无法定位当前程序，不能修改开机启动", ToastKind::Error);
                return false;
            };
            if let Err(error) = autostart::set_enabled(self.draft.launch_at_startup, &executable) {
                self.notify(format!("修改开机启动失败：{error:#}"), ToastKind::Error);
                return false;
            }
        }
        if let Some(store) = &self.store {
            if let Err(error) = store
                .save_settings(&self.draft)
                .and_then(|_| store.save_password(&self.draft.hotspot.passphrase))
            {
                self.notify(format!("保存设置失败：{error:#}"), ToastKind::Error);
                return false;
            }
        }
        self.saved = self.draft.clone();
        self.share.set_folder(self.saved.share_folder.clone());
        self.share.set_max_upload_mb(self.saved.max_upload_mb);
        self.zero_clients_since = None;
        if changed_hotspot {
            self.send_hotspot(
                HotspotCommand::Apply(self.saved.hotspot.clone()),
                "正在应用热点配置…",
            );
        } else if announce_success {
            self.notify("设置已保存", ToastKind::Success);
        }
        true
    }

    fn restore_default_settings(&mut self, ctx: &egui::Context) {
        let mut defaults = Settings::default();
        defaults.hotspot.passphrase = random_password(12);
        self.draft = defaults;
        sync_theme(ctx, self.draft.theme);
        if self.apply_settings(false) {
            self.notify("已恢复默认设置", ToastKind::Success);
        }
    }

    fn save_share_folder(&mut self) {
        if self.draft.share_folder.as_os_str().is_empty() {
            self.notify("共享目录不能为空", ToastKind::Error);
            return;
        }
        if let Err(error) = std::fs::create_dir_all(&self.draft.share_folder) {
            self.notify(format!("无法创建共享目录：{error}"), ToastKind::Error);
            return;
        }
        let mut updated = self.saved.clone();
        updated.share_folder = self.draft.share_folder.clone();
        if let Some(store) = &self.store {
            if let Err(error) = store.save_settings(&updated) {
                self.notify(format!("保存共享目录失败：{error:#}"), ToastKind::Error);
                return;
            }
        }
        self.saved.share_folder = self.draft.share_folder.clone();
        self.share.set_folder(self.saved.share_folder.clone());
        self.notify("共享目录已更新", ToastKind::Success);
    }

    fn begin_share(&mut self) {
        if let Err(error) = std::fs::create_dir_all(&self.draft.share_folder) {
            self.notify(format!("无法创建共享目录：{error}"), ToastKind::Error);
            return;
        }
        let Ok(program) = std::env::current_exe() else {
            self.notify("无法定位当前程序，不能添加防火墙规则", ToastKind::Error);
            return;
        };
        let port = self.share.port();
        if port == 0 {
            self.notify("文件服务尚未就绪，请查看上方错误信息", ToastKind::Error);
            return;
        }
        self.share.set_folder(self.draft.share_folder.clone());
        self.send_guard(
            GuardAction::AllowShare { port, program },
            "等待管理员确认文件互传防火墙规则…",
        );
    }

    fn end_share(&mut self) {
        self.share.set_enabled(false);
        self.send_guard(GuardAction::RemoveShare, "正在撤销文件互传防火墙规则…");
    }

    fn copy_text(&mut self, label: &str, value: String) {
        if value.is_empty() {
            self.notify(format!("没有可复制的{label}"), ToastKind::Info);
            return;
        }
        match crate::clipboard::set_text(&value) {
            Ok(()) => self.notify(format!("{label}已复制到剪贴板"), ToastKind::Success),
            Err(error) => self.notify(format!("复制到剪贴板失败：{error}"), ToastKind::Error),
        }
    }

    fn open_share_folder(&mut self) {
        let _ = std::fs::create_dir_all(&self.draft.share_folder);
        if let Err(error) = Command::new("explorer.exe")
            .arg(&self.draft.share_folder)
            .spawn()
        {
            self.notify(format!("无法打开共享目录：{error}"), ToastKind::Error);
        }
    }

    fn page_header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.page.title())
                        .size(22.0)
                        .strong()
                        .color(INK),
                );
                ui.add_space(1.0);
                ui.label(RichText::new(self.page.subtitle()).size(12.0).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(match self.page {
                        Page::Home => "实时状态",
                        Page::Devices => "2 秒自动刷新",
                        Page::Share => "局域网直连",
                        Page::Settings => "本机配置",
                        Page::About => "Apache 2.0",
                    })
                    .size(11.0)
                    .color(MUTED),
                );
            });
        });
        ui.add_space(14.0);
    }

    fn top_nav(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            brand_logo(ui, 32.0);
            ui.add_space(2.0);
            ui.label(RichText::new("热橙").size(15.0).strong().color(INK));
            ui.add_space(24.0);

            for page in [
                Page::Home,
                Page::Devices,
                Page::Share,
                Page::Settings,
                Page::About,
            ] {
                let selected = self.page == page;
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(78.0, 42.0), Sense::click());
                let foreground = if selected {
                    ORANGE_DARK
                } else if response.hovered() {
                    INK
                } else {
                    MUTED
                };
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    page.title(),
                    FontId::new(13.0, FontFamily::Proportional),
                    foreground.into(),
                );
                if selected {
                    let underline = Rect::from_min_max(
                        egui::pos2(rect.center().x - 15.0, rect.max.y - 3.0),
                        egui::pos2(rect.center().x + 15.0, rect.max.y),
                    );
                    ui.painter().rect_filled(underline, 2.0, ORANGE);
                }
                if response.clicked() {
                    self.page = page;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.pending_guard.is_some() || self.pending_hotspot.is_some() {
                    ui.add(egui::Spinner::new().size(14.0).color(ORANGE));
                }
                let (label, color) = if self.snapshot.running {
                    ("热点在线", GREEN)
                } else if self.snapshot.transitional {
                    ("正在切换", ORANGE_DARK)
                } else {
                    ("热点已关闭", MUTED)
                };
                ui.label(
                    RichText::new(format!("●  {label}"))
                        .size(12.0)
                        .strong()
                        .color(color),
                );
                ui.add_space(8.0);
                ui.label(RichText::new("LOCAL").size(10.0).color(MUTED));
            });
        });
    }

    fn overview_page(&mut self, ui: &mut egui::Ui) {
        let running = self.snapshot.running;
        let client_detail = if self.snapshot.max_clients > 0 {
            format!("最多支持 {} 台", self.snapshot.max_clients)
        } else {
            "由无线网卡决定".to_owned()
        };
        let upstream = if self.snapshot.upstream_name.trim().is_empty() {
            "未识别上游".to_owned()
        } else {
            self.snapshot.upstream_name.clone()
        };
        ui.columns(4, |columns| {
            metric_tile(
                &mut columns[0],
                "无线热点",
                if running { "在线" } else { "离线" },
                if running {
                    &self.snapshot.ssid
                } else {
                    "点击下方按钮开启共享"
                },
                if running { ORANGE } else { MUTED },
            );
            metric_tile(
                &mut columns[1],
                "已连接设备",
                &format!("{} 台", self.snapshot.client_count),
                &client_detail,
                PURPLE,
            );
            metric_tile(
                &mut columns[2],
                "上游网络",
                if self.snapshot.internet_access {
                    "在线"
                } else {
                    "受限"
                },
                &upstream,
                GREEN,
            );
            metric_tile(
                &mut columns[3],
                "文件互传",
                if self.share.is_enabled() {
                    "已开启"
                } else {
                    "已关闭"
                },
                if self.share.is_enabled() {
                    "随机令牌地址已生成"
                } else {
                    "在“文件互传”中开启"
                },
                CYAN,
            );
        });

        ui.add_space(14.0);
        let gap = 12.0;
        let left_width = ((ui.available_width() - gap) * 0.66).max(480.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, 306.0),
                Layout::top_down(Align::LEFT),
                |ui| self.hotspot_panel(ui),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new((ui.available_width() - 2.0).max(260.0), 306.0),
                Layout::top_down(Align::LEFT),
                |ui| self.network_link_panel(ui),
            );
        });

        if let Some(notice) = &self.snapshot.notice {
            ui.add_space(14.0);
            notice_card(ui, "当前无法使用热点", notice, true);
        } else if !self.snapshot.internet_access && self.snapshot.wide_area_network {
            ui.add_space(14.0);
            notice_card(
                ui,
                "上游网络可能需要认证",
                "请先在电脑浏览器完成校园网或酒店网络认证。手机需要单独认证的网络，本工具不会绕过其共享策略。",
                false,
            );
        }

        ui.add_space(14.0);
        section_card(ui, "快速开始", |ui| {
            ui.columns(3, |columns| {
                guide_step(
                    &mut columns[0],
                    "01",
                    "准备网络",
                    "电脑先接入 WiFi 或有线网络，并打开 WLAN。",
                );
                guide_step(
                    &mut columns[1],
                    "02",
                    "开启热点",
                    "核对名称和密码，点击“开启热点”。",
                );
                guide_step(
                    &mut columns[2],
                    "03",
                    "连接设备",
                    "手机连接热点；传文件时开启扫码互传。",
                );
            });
        });
    }

    fn hotspot_panel(&mut self, ui: &mut egui::Ui) {
        let running = self.snapshot.running;
        Frame::new()
            .fill(WHITE.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(12)
            .inner_margin(Margin::same(18))
            .shadow(card_shadow())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.painter().circle_filled(
                        ui.cursor().min + Vec2::new(4.0, 10.0),
                        4.0,
                        if running { ORANGE } else { MUTED },
                    );
                    ui.add_space(13.0);
                    ui.label(RichText::new("无线热点").size(14.0).strong().color(INK));
                    if running {
                        pill(ui, "运行中", ORANGE_SOFT, ORANGE_DARK);
                    } else if self.snapshot.transitional {
                        pill(ui, "切换中", ORANGE_SOFT, ORANGE_DARK);
                    } else {
                        pill(ui, "待机", SURFACE_MUTED, MUTED);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (label, fill, text_color): (&str, Color32, Color32) = if running {
                            ("关闭热点", WHITE.into(), INK.into())
                        } else {
                            ("开启热点", ORANGE.into(), Color32::WHITE)
                        };
                        let button = egui::Button::new(
                            RichText::new(label).size(13.0).strong().color(text_color),
                        )
                        .fill(fill)
                        .stroke(Stroke::new(1.0, if running { LINE } else { ORANGE }))
                        .corner_radius(7)
                        .min_size(Vec2::new(112.0, 34.0));
                        if ui
                            .add_enabled(self.pending_hotspot.is_none(), button)
                            .clicked()
                        {
                            self.toggle_hotspot();
                        }
                    });
                });
                ui.add_space(12.0);
                ui.add(egui::Separator::default().spacing(1.0));
                ui.add_space(14.0);

                if running {
                    let wifi_qr =
                        wifi_qr_payload(&self.snapshot.ssid, &self.saved.hotspot.passphrase);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            caption(ui, "WIFI 名称");
                            ui.label(
                                RichText::new(&self.snapshot.ssid)
                                    .size(23.0)
                                    .strong()
                                    .color(INK),
                            );
                        });
                        ui.add_space(36.0);
                        ui.vertical(|ui| {
                            caption(ui, "访问密码");
                            let masked = if self.show_password {
                                self.saved.hotspot.passphrase.clone()
                            } else {
                                "••••••••••••".into()
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(masked)
                                        .family(FontFamily::Monospace)
                                        .size(17.0)
                                        .color(INK),
                                );
                                if compact_button(
                                    ui,
                                    if self.show_password {
                                        "隐藏"
                                    } else {
                                        "显示"
                                    },
                                    false,
                                ) {
                                    self.show_password = !self.show_password;
                                }
                                if compact_button(ui, "复制", true) {
                                    self.copy_text(
                                        "热点密码",
                                        self.saved.hotspot.passphrase.clone(),
                                    );
                                }
                            });
                        });
                        ui.add_space((ui.available_width() - 136.0).max(0.0));
                        wifi_connect_qr(ui, &wifi_qr, 136.0);
                    });
                    ui.add_space(15.0);
                    Frame::new()
                        .fill(SURFACE_ALT.into())
                        .stroke(Stroke::new(1.0, BORDER_STRONG))
                        .corner_radius(8)
                        .inner_margin(Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("设备可搜索该 WiFi 名称并输入密码连接")
                                        .size(12.0)
                                        .color(MUTED),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} / {} 台设备",
                                            self.snapshot.client_count, self.snapshot.max_clients
                                        ))
                                        .size(12.0)
                                        .color(ORANGE_DARK),
                                    );
                                });
                            });
                        });
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("准备把电脑网络分享给手机")
                                .size(20.0)
                                .strong()
                                .color(INK),
                        );
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new("先连接互联网并打开 WLAN，然后点击右上角“开启热点”。")
                                .size(12.0)
                                .color(MUTED),
                        );
                        ui.add_space(10.0);
                    });
                }
            });
    }

    fn network_link_panel(&mut self, ui: &mut egui::Ui) {
        Frame::new()
            .fill(WHITE.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(12)
            .inner_margin(Margin::same(18))
            .shadow(card_shadow())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("连接链路").size(14.0).strong().color(INK));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("实时").size(11.0).color(MUTED));
                    });
                });
                ui.add_space(11.0);
                ui.add(egui::Separator::default().spacing(1.0));
                ui.add_space(12.0);
                link_node(
                    ui,
                    "WAN",
                    if self.snapshot.wide_area_network {
                        "无线上游"
                    } else {
                        "有线 / 系统上游"
                    },
                    &self.snapshot.upstream_name,
                    GREEN,
                    self.snapshot.internet_access,
                );
                link_connector(
                    ui,
                    if self.snapshot.internet_access {
                        GREEN
                    } else {
                        MUTED
                    },
                );
                link_node(
                    ui,
                    "AP",
                    "本机移动热点",
                    &format!(
                        "{} · {} 台已连接",
                        if self.snapshot.running {
                            "正在广播"
                        } else {
                            "尚未开启"
                        },
                        self.snapshot.client_count
                    ),
                    ORANGE,
                    self.snapshot.running,
                );
                link_connector(
                    ui,
                    if self.share.is_enabled() {
                        ORANGE
                    } else {
                        MUTED
                    },
                );
                link_node(
                    ui,
                    "LAN",
                    "局域网文件互传",
                    if self.share.is_enabled() {
                        "随机令牌页面可访问"
                    } else {
                        "等待手动开启"
                    },
                    CYAN,
                    self.share.is_enabled(),
                );
                ui.add_space(12.0);
                ui.label(
                    RichText::new("访问令牌与热点密码只保存在本机")
                        .size(11.0)
                        .color(MUTED),
                );
            });
    }

    fn devices_page(&mut self, ui: &mut egui::Ui) {
        if !self.snapshot.running {
            empty_card(
                ui,
                "热点尚未开启",
                "开启热点后，已连接设备的名称、IP 和 MAC 会显示在这里。",
                Some(("前往概览页", Page::Home)),
                &mut self.page,
            );
            return;
        }
        if self.snapshot.clients.is_empty() {
            empty_card(
                ui,
                "暂时没有设备连接",
                "设备连接热点后通常会在数秒内出现，本页每 2 秒自动刷新。",
                None,
                &mut self.page,
            );
            return;
        }

        let clients = self.snapshot.clients.clone();
        for client in clients {
            let key = client.mac.clone();
            let memory = self.devices.devices.get(&key).cloned().unwrap_or_default();
            let mut draft = self
                .device_drafts
                .get(&key)
                .cloned()
                .unwrap_or_else(|| DeviceDraft {
                    alias: memory.alias.clone(),
                    limit_mbps: memory.limit_kbps as f32 / 1000.0,
                });
            let display_name = if !draft.alias.trim().is_empty() {
                draft.alias.trim().to_owned()
            } else if let Some(host) = &client.host_name {
                host.clone()
            } else {
                "新设备".into()
            };

            Frame::new()
                .fill(WHITE.into())
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(8)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let status_color = if memory.blocked { RED } else { GREEN };
                        ui.painter().circle_filled(
                            ui.cursor().min + Vec2::new(5.0, 12.0),
                            5.0,
                            status_color,
                        );
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&display_name).size(14.0).strong().color(INK),
                                );
                                if memory.blocked {
                                    pill(ui, "已应用禁止策略", RED_SOFT, RED);
                                } else if memory.limit_kbps > 0 {
                                    pill(
                                        ui,
                                        &format!(
                                            "限速 {:.1} Mbps",
                                            memory.limit_kbps as f32 / 1000.0
                                        ),
                                        ORANGE_SOFT,
                                        ORANGE_DARK,
                                    );
                                }
                            });
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!(
                                    "{}  ·  {}",
                                    client.ip.as_deref().unwrap_or("尚未取得 IP"),
                                    key
                                ))
                                .size(11.0)
                                .color(MUTED),
                            );
                        });
                    });
                    ui.add_space(11.0);
                    ui.add(egui::Separator::default().spacing(1.0));
                    ui.add_space(9.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("备注").size(11.0).color(MUTED));
                        let response = ui.add(
                            TextEdit::singleline(&mut draft.alias)
                                .hint_text("例如：我的手机")
                                .desired_width(190.0),
                        );
                        if response.changed() {
                            self.devices.devices.entry(key.clone()).or_default().alias =
                                draft.alias.trim().to_owned();
                            self.persist_devices();
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new("限速").size(11.0).color(MUTED));
                        ui.add(
                            egui::DragValue::new(&mut draft.limit_mbps)
                                .range(0.0..=100.0)
                                .speed(0.1)
                                .suffix(" Mbps"),
                        );
                        let has_ip = client.ip.is_some();
                        let apply_limit = ui
                            .add_enabled(
                                has_ip && self.pending_guard.is_none(),
                                egui::Button::new("应用限速").corner_radius(6),
                            )
                            .on_disabled_hover_text("Windows 尚未返回该设备的 IPv4 地址");
                        if apply_limit.clicked() {
                            if let Some(ip) = &client.ip {
                                let kbps = if draft.limit_mbps < 0.064 {
                                    0
                                } else {
                                    (draft.limit_mbps * 1000.0).round() as u64
                                };
                                self.send_guard(
                                    GuardAction::SetLimit {
                                        ip: ip.clone(),
                                        kbps,
                                    },
                                    "等待管理员确认 QoS 限速…",
                                );
                            }
                        }
                        let block_label = if memory.blocked {
                            "解除禁止"
                        } else {
                            "禁止联网"
                        };
                        let block_button = ui.add_enabled(
                            has_ip && self.pending_guard.is_none(),
                            egui::Button::new(
                                RichText::new(block_label).color(if memory.blocked {
                                    GREEN
                                } else {
                                    RED
                                }),
                            )
                            .fill(if memory.blocked { GREEN_SOFT } else { RED_SOFT })
                            .corner_radius(6),
                        );
                        if block_button.clicked() {
                            if let Some(ip) = &client.ip {
                                self.send_guard(
                                    GuardAction::SetBlock {
                                        ip: ip.clone(),
                                        blocked: !memory.blocked,
                                    },
                                    "等待管理员确认设备防火墙策略…",
                                );
                            }
                        }
                    });
                });
            self.device_drafts.insert(key, draft);
            ui.add_space(7.0);
        }

        ui.add_space(9.0);
        notice_card(
            ui,
            "设备策略说明",
            "禁止联网和限速通过 Windows 防火墙、QoS 的当前会话规则实现，会逐次请求管理员授权。Windows 移动热点使用网络转发，不同系统的实际拦截/限速效果可能存在差异；需要完全隔离时请关闭热点或更改密码。",
            false,
        );
    }

    fn share_page(&mut self, ui: &mut egui::Ui) {
        if let Some(error) = &self.share_server_error {
            notice_card(ui, "文件服务未启动", error, true);
            ui.add_space(14.0);
        }
        let enabled = self.share.is_enabled();
        let url = if enabled {
            self.hotspot_ip
                .as_deref()
                .map(|host| self.share.share_url(host))
        } else {
            None
        };

        Frame::new()
            .fill(WHITE.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(12)
            .inner_margin(Margin::same(18))
            .shadow(card_shadow())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if enabled {
                                "手机扫码互传已开启"
                            } else {
                                "从手机浏览器传文件"
                            })
                            .size(16.0)
                            .strong()
                            .color(INK),
                        );
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new("每次开启都会生成新的随机令牌，关闭后旧二维码立即失效。")
                                .size(11.5)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if enabled {
                            if ui
                                .add_enabled(
                                    self.pending_guard.is_none(),
                                    egui::Button::new("关闭互传").corner_radius(7),
                                )
                                .clicked()
                            {
                                self.end_share();
                            }
                        } else if ui
                            .add_enabled(
                                self.pending_guard.is_none() && self.share_server_error.is_none(),
                                egui::Button::new(
                                    RichText::new("开启互传").strong().color(Color32::WHITE),
                                )
                                .fill(ORANGE)
                                .corner_radius(7)
                                .min_size(Vec2::new(108.0, 36.0)),
                            )
                            .clicked()
                        {
                            self.begin_share();
                        }
                    });
                });
            });

        ui.add_space(14.0);
        if enabled {
            Frame::new()
                .fill(WHITE.into())
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(12)
                .inner_margin(Margin::same(18))
                .shadow(card_shadow())
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let Some(address) = url.as_deref() {
                            qr_card(ui, address);
                            ui.add_space(18.0);
                        }
                        ui.vertical(|ui| {
                            if let Some(address) = url.as_deref() {
                                ui.label(
                                    RichText::new("用手机相机或浏览器扫码")
                                        .size(16.0)
                                        .strong()
                                        .color(INK),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(address)
                                        .family(FontFamily::Monospace)
                                        .size(13.0)
                                        .color(ORANGE_DARK),
                                );
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new("复制地址")
                                                .fill(ORANGE_SOFT)
                                                .corner_radius(6),
                                        )
                                        .clicked()
                                    {
                                        self.copy_text("互传地址", address.to_owned());
                                    }
                                    if ui
                                        .add(egui::Button::new("刷新二维码").corner_radius(6))
                                        .clicked()
                                    {
                                        self.share.set_enabled(true);
                                        self.notify("已生成新的随机访问地址", ToastKind::Success);
                                    }
                                });
                            } else {
                                ui.add(egui::Spinner::new().color(ORANGE));
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("等待 Windows 分配热点地址")
                                        .size(17.0)
                                        .strong()
                                        .color(INK),
                                );
                                ui.add_space(5.0);
                                ui.label(
                                    RichText::new(
                                        "请先到概览页开启热点；虚拟网卡就绪后二维码会自动出现。",
                                    )
                                    .size(12.0)
                                    .color(MUTED),
                                );
                            }
                            ui.add_space(14.0);
                            let (count, bytes, last) = self.share.upload_stats();
                            ui.label(
                                RichText::new(format!(
                                    "本次已接收 {count} 个文件 · {}",
                                    format_bytes(bytes)
                                ))
                                .size(12.0)
                                .color(MUTED),
                            );
                            if let Some(name) = last {
                                ui.label(
                                    RichText::new(format!("最近上传：{name}"))
                                        .size(12.0)
                                        .color(GREEN),
                                );
                            }
                        });
                    });
                });
        } else {
            empty_card(
                ui,
                "互传当前已关闭",
                "开启后 Windows 会请求一次管理员授权，用于只放行本程序的局域网 TCP 入站端口。",
                None,
                &mut self.page,
            );
        }

        ui.add_space(16.0);
        section_card(ui, "共享目录", |ui| {
            ui.horizontal(|ui| {
                let mut folder_text = self.draft.share_folder.to_string_lossy().into_owned();
                let response = ui.add(
                    TextEdit::singleline(&mut folder_text)
                        .desired_width((ui.available_width() - 180.0).max(260.0)),
                );
                if response.changed() {
                    // 草稿路径在点击“应用目录”前不会暴露给 HTTP 服务。
                    self.draft.share_folder = PathBuf::from(folder_text.trim());
                }
                if ui
                    .add(egui::Button::new("应用目录").corner_radius(9))
                    .clicked()
                {
                    self.save_share_folder();
                }
                if ui
                    .add(egui::Button::new("打开文件夹").corner_radius(9))
                    .clicked()
                {
                    self.open_share_folder();
                }
            });
            ui.add_space(7.0);
            ui.label(
                RichText::new(
                    "手机上传的文件会保存在此目录；目录中的普通文件会出现在手机下载列表。",
                )
                .size(12.0)
                .color(MUTED),
            );
        });

        ui.add_space(16.0);
        section_card(ui, "使用提示", |ui| {
            step_row(ui, "1", "连接热点", "手机连接电脑开启的 WiFi 热点。");
            step_row(
                ui,
                "2",
                "扫描二维码",
                "识别上方二维码，在浏览器打开热橙互传。",
            );
            step_row(
                ui,
                "3",
                "选择文件",
                "上传支持多选；电脑放进共享目录的文件可直接在手机下载。",
            );
        });
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        section_card(ui, "外观", |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("应用主题").size(13.0).strong().color(INK));
                    ui.label(
                        RichText::new("跟随系统会响应 Windows 的浅色/深色模式变化")
                            .size(11.5)
                            .color(MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for theme in [AppTheme::Dark, AppTheme::Light, AppTheme::System] {
                        let selected = self.draft.theme == theme;
                        let button = egui::Button::new(
                            RichText::new(theme.label()).size(12.0).color(if selected {
                                ORANGE_DARK
                            } else {
                                INK
                            }),
                        )
                        .fill(if selected { ORANGE_SOFT } else { SURFACE_ALT })
                        .stroke(Stroke::new(1.0, if selected { ORANGE } else { LINE }))
                        .corner_radius(7)
                        .min_size(Vec2::new(76.0, 34.0));
                        if ui.add(button).clicked() && !selected {
                            self.draft.theme = theme;
                            sync_theme(ui.ctx(), theme);
                            self.apply_settings(false);
                        }
                    }
                });
            });
            ui.add_space(7.0);
            ui.label(
                RichText::new(format!(
                    "当前显示：{}",
                    if active_palette().paper == DARK_PALETTE.paper {
                        "深色"
                    } else {
                        "浅色"
                    }
                ))
                .size(11.0)
                .color(MUTED),
            );
        });

        ui.add_space(15.0);
        section_card(ui, "无线热点", |ui| {
            field_label(ui, "WiFi 名称");
            let ssid_response = ui.add(
                TextEdit::singleline(&mut self.draft.hotspot.ssid)
                    .hint_text("支持中文，最多 32 字节")
                    .desired_width(f32::INFINITY),
            );
            if ssid_response.changed() {
                self.schedule_settings_apply();
            }
            ui.add_space(13.0);
            field_label(ui, "热点密码");
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 170.0).max(260.0);
                let password_response = ui.add(
                    TextEdit::singleline(&mut self.draft.hotspot.passphrase)
                        .password(true)
                        .hint_text("8～63 个 ASCII 字符")
                        .desired_width(width),
                );
                if password_response.changed() {
                    self.schedule_settings_apply();
                }
                if ui.button("随机生成").clicked() {
                    self.draft.hotspot.passphrase = random_password(12);
                    self.show_password = true;
                    self.apply_settings(false);
                }
            });
            ui.add_space(13.0);
            field_label(ui, "无线频段");
            let mut band_changed = false;
            ui.horizontal(|ui| {
                band_changed |= ui
                    .radio_value(
                        &mut self.draft.hotspot.band,
                        BandPreference::Auto,
                        "自动（推荐）",
                    )
                    .changed();
                ui.add_enabled_ui(self.snapshot.band_supported_24, |ui| {
                    band_changed |= ui
                        .radio_value(
                            &mut self.draft.hotspot.band,
                            BandPreference::Prefer24,
                            "2.4 GHz",
                        )
                        .changed();
                });
                ui.add_enabled_ui(self.snapshot.band_supported_5, |ui| {
                    band_changed |= ui
                        .radio_value(
                            &mut self.draft.hotspot.band,
                            BandPreference::Prefer5,
                            "5 GHz",
                        )
                        .changed();
                });
            });
            if band_changed {
                self.apply_settings(false);
            }
            ui.add_space(5.0);
            ui.label(
                RichText::new(
                    "频段是否可选由无线网卡、驱动和当前系统决定；自动模式由 Windows 选择。",
                )
                .size(12.0)
                .color(MUTED),
            );
        });

        ui.add_space(15.0);
        section_card(ui, "自动关闭与启动", |ui| {
            let auto_stop_changed = ui
                .checkbox(
                    &mut self.draft.auto_stop_enabled,
                    "连续无设备连接时自动关闭热点",
                )
                .changed();
            if auto_stop_changed {
                self.apply_settings(false);
            }
            let mut minutes_changed = false;
            ui.add_enabled_ui(self.draft.auto_stop_enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.label("连续无设备连接");
                    minutes_changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.draft.auto_stop_minutes)
                                .range(1..=720)
                                .suffix(" 分钟"),
                        )
                        .changed();
                    ui.label("后自动关闭热点");
                });
            });
            if minutes_changed {
                self.schedule_settings_apply();
            }
            ui.label(
                RichText::new(
                    "此开关默认关闭。热点运行期间会暂时停用 Windows 的“无连接自动关闭”计时器，停止热点或退出应用时恢复；电脑睡眠、节能策略或手动关闭 WLAN 仍可能中断热点。",
                )
                .size(12.0)
                .color(MUTED),
            );
            ui.add_space(12.0);
            let auto_start_changed = ui
                .checkbox(&mut self.draft.auto_start, "启动热橙时自动开启 WiFi 热点")
                .changed();
            if auto_start_changed {
                self.apply_settings(false);
            }
            let autostart_changed = ui
                .checkbox(
                    &mut self.draft.launch_at_startup,
                    "登录 Windows 后自动启动热橙",
                )
                .changed();
            if autostart_changed {
                self.apply_settings(false);
            }
            ui.add_space(5.0);
            ui.label(
                RichText::new("点击窗口关闭按钮只会最小化到系统托盘；需要完全退出时请使用托盘菜单“退出热橙”。")
                    .size(12.0)
                    .color(MUTED),
            );
        });

        ui.add_space(15.0);
        section_card(ui, "文件互传", |ui| {
            ui.horizontal(|ui| {
                ui.label("单个文件上限");
                let upload_limit_changed = ui
                    .add(
                        egui::DragValue::new(&mut self.draft.max_upload_mb)
                            .range(1..=4096)
                            .suffix(" MB"),
                    )
                    .changed();
                if upload_limit_changed {
                    self.schedule_settings_apply();
                }
                ui.label(format!("服务端口 {}", self.share.port()));
            });
            ui.label(
                RichText::new(
                    "端口默认从 21210 起自动寻找可用值；修改设置后会自动保存并立即生效。",
                )
                .size(12.0)
                .color(MUTED),
            );
        });

        ui.add_space(18.0);
        Frame::new()
            .fill(SURFACE_ALT.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(9)
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("设置自动生效").size(13.0).strong().color(INK));
                        ui.label(
                            RichText::new("修改后会自动保存并应用，无需手动确认。")
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                true,
                                egui::Button::new(RichText::new("恢复默认设置").color(RED))
                                    .fill(RED_SOFT)
                                    .stroke(Stroke::new(1.0, ERROR_BORDER))
                                    .corner_radius(8)
                                    .min_size(Vec2::new(118.0, 34.0)),
                            )
                            .clicked()
                        {
                            self.restore_default_settings(ui.ctx());
                        }
                    });
                });
            });

        ui.add_space(17.0);
        notice_card(
            ui,
            "兼容边界与隐私",
            "本程序调用 Windows 10/11 官方移动热点接口，不使用虚拟网卡驱动或认证绕过。隐藏 SSID 未在 Windows 公共热点接口中开放；学校或单位网络若禁止共享、要求重复认证或限制多设备，应遵守其网络策略。",
            false,
        );
    }

    fn about_page(&mut self, ui: &mut egui::Ui) {
        Frame::new()
            .fill(WHITE.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(12)
            .inner_margin(Margin::same(20))
            .shadow(card_shadow())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    brand_logo(ui, 56.0);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("热橙").size(23.0).strong().color(INK));
                            pill(
                                ui,
                                &format!("v{}", updater::CURRENT_VERSION),
                                ORANGE_SOFT,
                                ORANGE_DARK,
                            );
                            pill(ui, "Apache 2.0", GREEN_SOFT, GREEN);
                        });
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new("Windows 移动热点、设备管理与局域网文件互传工具")
                                .size(12.5)
                                .color(MUTED),
                        );
                        ui.label(
                            RichText::new("Rust · egui · Windows 10/11")
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                    ui.add_space((ui.available_width() - 102.0).max(0.0));
                    if ui
                        .add(
                            egui::Button::new(RichText::new("退出应用").size(12.0).color(RED))
                                .fill(RED_SOFT)
                                .stroke(Stroke::new(1.0, ERROR_BORDER))
                                .corner_radius(8)
                                .min_size(Vec2::new(102.0, 36.0)),
                        )
                        .clicked()
                    {
                        self.exit_requested = true;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });

        ui.add_space(14.0);
        let gap = 14.0;
        let left_width = (ui.available_width() - gap) * 0.5;
        let top_card_height = if matches!(self.update_state, UpdateState::Error(_)) {
            190.0
        } else {
            148.0
        };
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, top_card_height),
                Layout::top_down(Align::LEFT),
                |ui| self.repository_card(ui, top_card_height),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), top_card_height),
                Layout::top_down(Align::LEFT),
                |ui| self.update_card(ui, top_card_height),
            );
        });

        ui.add_space(14.0);
        self.about_action_rows(ui);
    }

    fn repository_card(&mut self, ui: &mut egui::Ui, card_height: f32) {
        Frame::new()
            .fill(WHITE.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(12)
            .inner_margin(Margin::same(18))
            .shadow(card_shadow())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(card_height - 36.0);
                ui.horizontal(|ui| {
                    about_icon_box(ui, "GH", 42.0, ORANGE_SOFT, ORANGE_DARK);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("GitHub 仓库").size(14.0).strong().color(INK));
                        ui.label(
                            RichText::new("github.com/kevinw-m/orange-hotspot")
                                .family(FontFamily::Monospace)
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("↗").size(17.0).color(ORANGE_DARK))
                                    .fill(Color32::TRANSPARENT)
                                    .frame(false)
                                    .min_size(Vec2::splat(34.0)),
                            )
                            .on_hover_text("在浏览器打开仓库")
                            .clicked()
                        {
                            self.open_repository_page(updater::REPOSITORY_URL);
                        }
                    });
                });
                ui.add_space(12.0);
                ui.add(egui::Separator::default().spacing(1.0));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    for (label, url) in [
                        ("◎  问题反馈", format!("{}/issues", updater::REPOSITORY_URL)),
                        (
                            "▢  讨论区",
                            format!("{}/discussions", updater::REPOSITORY_URL),
                        ),
                        ("◇  发行版", format!("{}/releases", updater::REPOSITORY_URL)),
                    ] {
                        let button = egui::Button::new(RichText::new(label).size(12.0).color(INK))
                            .fill(SURFACE_ALT)
                            .stroke(Stroke::new(1.0, LINE))
                            .corner_radius(7)
                            .min_size(Vec2::new(104.0, 32.0));
                        if ui.add(button).clicked() {
                            self.open_repository_page(&url);
                        }
                    }
                });
            });
    }

    fn update_card(&mut self, ui: &mut egui::Ui, card_height: f32) {
        Frame::new()
            .fill(WHITE.into())
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(12)
            .inner_margin(Margin::same(18))
            .shadow(card_shadow())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(card_height - 36.0);
                ui.horizontal(|ui| {
                    about_icon_box(ui, "UP", 42.0, ORANGE_SOFT, ORANGE_DARK);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("检查更新").size(14.0).strong().color(INK));
                        ui.label(
                            RichText::new(format!("当前版本 v{}", updater::CURRENT_VERSION))
                                .family(FontFamily::Monospace)
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let checking = matches!(self.update_state, UpdateState::Checking);
                        let label = if checking {
                            "正在检查…"
                        } else if matches!(self.update_state, UpdateState::Idle) {
                            "检查更新"
                        } else {
                            "重新检查"
                        };
                        if ui
                            .add_enabled(
                                !checking,
                                egui::Button::new(label)
                                    .fill(SURFACE_ALT)
                                    .stroke(Stroke::new(1.0, LINE))
                                    .corner_radius(7),
                            )
                            .clicked()
                        {
                            self.update_state = UpdateState::Checking;
                            updater::spawn_check(self.update_tx.clone());
                        }
                    });
                });
                ui.add_space(10.0);
                match &self.update_state {
                    UpdateState::Idle => {
                        ui.label(
                            RichText::new("通过 GitHub 最新 Release 检查是否有新版本。")
                                .size(11.5)
                                .color(MUTED),
                        );
                    }
                    UpdateState::Checking => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(14.0).color(ORANGE));
                            ui.label(RichText::new("正在连接 GitHub…").size(11.5).color(MUTED));
                        });
                    }
                    UpdateState::Available(info) => {
                        ui.horizontal(|ui| {
                            pill(ui, "发现新版本", GREEN_SOFT, GREEN);
                            ui.label(
                                RichText::new(format!("最新 v{}", info.latest_version))
                                    .strong()
                                    .color(INK),
                            );
                        });
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(format!(
                                "{} · 当前 v{}",
                                if info.published_at.len() >= 10 {
                                    &info.published_at[..10]
                                } else {
                                    "发布日期未知"
                                },
                                info.current_version
                            ))
                            .size(11.0)
                            .color(MUTED),
                        );
                        ui.add_space(7.0);
                        if ui
                            .add(
                                egui::Button::new("打开发布页面")
                                    .fill(ORANGE_SOFT)
                                    .corner_radius(7),
                            )
                            .clicked()
                        {
                            match platform::open_repository_url(&info.release_url) {
                                Ok(()) => {}
                                Err(error) => self.notify(
                                    format!("无法打开发布页面：{error:#}"),
                                    ToastKind::Error,
                                ),
                            }
                        }
                    }
                    UpdateState::UpToDate(info) => {
                        ui.horizontal(|ui| {
                            pill(ui, "已是最新", GREEN_SOFT, GREEN);
                            ui.label(
                                RichText::new(format!("GitHub 最新 v{}", info.latest_version))
                                    .size(11.5)
                                    .color(MUTED),
                            );
                        });
                    }
                    UpdateState::Error(error) => {
                        Frame::new()
                            .fill(RED_SOFT.into())
                            .corner_radius(7)
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(RichText::new(error).size(11.5).color(RED));
                            });
                        ui.add_space(7.0);
                        if ui
                            .add(
                                egui::Button::new("打开 Releases 页面")
                                    .fill(SURFACE_ALT)
                                    .corner_radius(7),
                            )
                            .clicked()
                        {
                            match platform::open_repository_url(updater::RELEASES_URL) {
                                Ok(()) => {}
                                Err(error) => self.notify(
                                    format!("无法打开 Releases 页面：{error:#}"),
                                    ToastKind::Error,
                                ),
                            }
                        }
                    }
                }
            });
    }

    fn about_action_rows(&mut self, ui: &mut egui::Ui) {
        if about_action_row(
            ui,
            "§",
            GREEN_SOFT,
            GREEN,
            "许可证",
            "热橙是开源软件，依据 Apache License 2.0 发布，可按许可条款使用、修改和再分发。",
            "查看许可证",
        ) {
            self.show_license_dialog = true;
        }
        ui.add_space(9.0);
        if about_action_row(
            ui,
            "{ }",
            ORANGE_SOFT,
            ORANGE_DARK,
            "第三方组件",
            "egui、Tokio、Windows crate、托盘与剪贴板等组件遵循各自的许可证。",
            "查看声明",
        ) {
            self.show_third_party_dialog = true;
        }
        ui.add_space(9.0);
        if about_action_row(
            ui,
            "LOG",
            SURFACE_ALT,
            PURPLE,
            "日志",
            "仅保存在本机，不记录热点密码、访问令牌或文件内容。公开日志前请检查路径中的用户名。",
            "打开日志文件夹",
        ) {
            self.open_logs_folder();
        }
    }

    fn open_repository_page(&mut self, url: &str) {
        if let Err(error) = platform::open_repository_url(url) {
            self.notify(format!("无法打开 GitHub 页面：{error:#}"), ToastKind::Error);
        }
    }

    fn open_logs_folder(&mut self) {
        let Some(folder) = self.store.as_ref().map(|store| store.root().to_path_buf()) else {
            self.notify("应用数据目录不可用", ToastKind::Error);
            return;
        };
        if let Err(error) = std::fs::create_dir_all(&folder) {
            self.notify(format!("无法创建日志目录：{error}"), ToastKind::Error);
            return;
        }
        if let Err(error) = Command::new("explorer.exe").arg(&folder).spawn() {
            self.notify(format!("无法打开日志目录：{error}"), ToastKind::Error);
        }
    }

    fn show_about_dialogs(&mut self, ctx: &egui::Context) {
        if self.show_license_dialog {
            let response = egui::Modal::new(Id::unique("orange-hotspot-license-modal"))
                .backdrop_color(Color32::from_black_alpha(120))
                .frame(about_modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(640.0);
                    let mut close = about_modal_header(
                        ui,
                        "AL",
                        "许可证 · Apache License 2.0",
                        "热橙依据 Apache License 2.0 发布，允许商业使用、修改和再分发。",
                    );
                    Frame::new()
                        .inner_margin(Margin::symmetric(18, 14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            Frame::new()
                                .fill(SURFACE_ALT.into())
                                .stroke(Stroke::new(1.0, LINE))
                                .corner_radius(8)
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ScrollArea::vertical()
                                        .id_salt("orange-hotspot-license-modal-scroll")
                                        .auto_shrink([false, true])
                                        .max_height(350.0)
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new(LICENSE_TEXT)
                                                    .family(FontFamily::Monospace)
                                                    .size(10.5)
                                                    .color(MUTED),
                                            );
                                        });
                                });
                            ui.add_space(12.0);
                            if about_modal_footer(
                                ui,
                                "Apache License 2.0 · 2026 Orange Hotspot contributors",
                            ) {
                                close = true;
                            }
                        });
                    close
                });
            if response.inner || response.should_close() {
                self.show_license_dialog = false;
            }
        }

        if self.show_third_party_dialog {
            let response = egui::Modal::new(Id::unique("orange-hotspot-third-party-modal"))
                .backdrop_color(Color32::from_black_alpha(120))
                .frame(about_modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(610.0);
                    let mut close = about_modal_header(
                        ui,
                        "{ }",
                        "第三方组件许可",
                        "主要第三方组件及其许可证；完整依赖许可见各组件仓库。",
                    );
                    Frame::new()
                        .inner_margin(Margin::symmetric(18, 14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for (name, license, purpose) in [
                                ("egui / eframe", "MIT OR Apache-2.0", "原生桌面界面"),
                                ("axum / tokio", "MIT", "局域网文件互传"),
                                ("windows-rs", "MIT OR Apache-2.0", "Windows 系统接口"),
                                ("tray-icon / muda", "MIT OR Apache-2.0", "系统托盘与菜单"),
                                ("clipboard-win", "BSL-1.0", "Windows 剪贴板"),
                                ("ureq", "MIT OR Apache-2.0", "GitHub 更新检查"),
                            ] {
                                Frame::new()
                                    .fill(SURFACE_ALT.into())
                                    .stroke(Stroke::new(1.0, LINE))
                                    .corner_radius(6)
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.add_sized(
                                                [150.0, 18.0],
                                                egui::Label::new(
                                                    RichText::new(name).size(11.0).color(INK),
                                                ),
                                            );
                                            ui.add_sized(
                                                [150.0, 18.0],
                                                egui::Label::new(
                                                    RichText::new(license)
                                                        .family(FontFamily::Monospace)
                                                        .size(10.5)
                                                        .color(ORANGE_DARK),
                                                ),
                                            );
                                            ui.label(
                                                RichText::new(purpose).size(11.0).color(MUTED),
                                            );
                                        });
                                    });
                                ui.add_space(6.0);
                            }
                            ui.add_space(6.0);
                            if about_modal_footer(
                                ui,
                                "组件版权归各自作者所有，许可证以组件仓库为准",
                            ) {
                                close = true;
                            }
                        });
                    close
                });
            if response.inner || response.should_close() {
                self.show_third_party_dialog = false;
            }
        }
    }

    #[allow(dead_code)]
    fn show_about_dialogs_window(&mut self, ctx: &egui::Context) {
        if self.show_license_dialog {
            let mut open = true;
            egui::Window::new("Apache License 2.0")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(640.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("热橙依据 Apache License 2.0 发布")
                            .size(13.0)
                            .strong()
                            .color(INK),
                    );
                    ui.add_space(8.0);
                    Frame::new()
                        .fill(SURFACE_ALT.into())
                        .stroke(Stroke::new(1.0, LINE))
                        .corner_radius(8)
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("orange-hotspot-license-dialog-scroll")
                                .auto_shrink([false, true])
                                .max_height(340.0)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new(LICENSE_TEXT)
                                            .family(FontFamily::Monospace)
                                            .size(10.5)
                                            .color(MUTED),
                                    );
                                });
                        });
                });
            self.show_license_dialog = open;
        }

        if self.show_third_party_dialog {
            let mut open = true;
            egui::Window::new("第三方组件许可")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(610.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("主要第三方组件及其许可证")
                            .size(13.0)
                            .strong()
                            .color(INK),
                    );
                    ui.add_space(10.0);
                    for (name, license, purpose) in [
                        ("egui / eframe", "MIT OR Apache-2.0", "原生桌面界面"),
                        ("axum / tokio", "MIT", "局域网文件互传"),
                        ("windows-rs", "MIT OR Apache-2.0", "Windows 系统接口"),
                        ("tray-icon / muda", "MIT OR Apache-2.0", "系统托盘与菜单"),
                        ("clipboard-win", "BSL-1.0", "Windows 剪贴板"),
                        ("ureq", "MIT OR Apache-2.0", "GitHub 更新检查"),
                    ] {
                        Frame::new()
                            .fill(SURFACE_ALT.into())
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [150.0, 18.0],
                                        egui::Label::new(RichText::new(name).size(11.0).color(INK)),
                                    );
                                    ui.add_sized(
                                        [150.0, 18.0],
                                        egui::Label::new(
                                            RichText::new(license)
                                                .family(FontFamily::Monospace)
                                                .size(10.5)
                                                .color(ORANGE_DARK),
                                        ),
                                    );
                                    ui.label(RichText::new(purpose).size(11.0).color(MUTED));
                                });
                            });
                        ui.add_space(5.0);
                    }
                });
            self.show_third_party_dialog = open;
        }
    }

    fn show_toast(&self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else {
            return;
        };
        let (icon, accent, soft): (&str, Color32, Color32) = match toast.kind {
            ToastKind::Info => ("i", ORANGE.into(), ORANGE_SOFT.into()),
            ToastKind::Success => ("✓", GREEN.into(), GREEN_SOFT.into()),
            ToastKind::Error => ("!", RED.into(), RED_SOFT.into()),
        };
        egui::Area::new(Id::unique("orange-hotspot-toast"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-24.0, 72.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(WHITE.into())
                    .stroke(Stroke::new(1.0, LINE))
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(12, 9))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 5],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(45),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                            ui.painter().circle_filled(icon_rect.center(), 11.0, soft);
                            ui.painter().text(
                                icon_rect.center(),
                                Align2::CENTER_CENTER,
                                icon,
                                FontId::new(12.0, FontFamily::Proportional),
                                accent,
                            );
                            ui.add_space(3.0);
                            ui.set_max_width(430.0);
                            ui.label(RichText::new(&toast.message).size(12.5).strong().color(INK));
                        });
                    });
            });
    }

    fn poll_tray_commands(&mut self, ctx: &egui::Context) {
        let mut show_window = !self.exit_requested
            && self
                .single_instance
                .as_ref()
                .is_some_and(platform::SingleInstanceGuard::take_activation_request);
        let mut quit = false;
        if let Some(tray) = &self.tray {
            while let Some(command) = tray.try_recv() {
                match command {
                    TrayCommand::Show => show_window = true,
                    TrayCommand::Quit => quit = true,
                }
            }
        }
        if show_window {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if quit {
            self.exit_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if close_requested && self.tray.is_some() && !self.exit_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }
}

impl eframe::App for OrangeHotspotApp {
    /// 在窗口隐藏时继续接收热点、托盘和剪贴板相关状态。
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self
            .settings_apply_due
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.apply_settings(false);
        }
        sync_theme(ctx, self.draft.theme);
        if self.last_page != self.page {
            self.last_page = self.page;
            self.scroll_top_frames = 12;
        }
        self.poll_background_events();
        self.poll_tray_commands(ctx);
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    /// 每帧接收后台事件并绘制当前页面；网络操作均在后台线程执行。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(200));

        egui::Panel::top("orange-top-nav")
            .exact_size(58.0)
            .resizable(false)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(TOP_BAR.into())
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(18, 0)),
            )
            .show(ui, |ui| self.top_nav(ui));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(PAPER.into())
                    .inner_margin(Margin::symmetric(24, 16)),
            )
            .show(ui, |ui| {
                self.page_header(ui);
                let scroll_to_top = self.scroll_top_frames > 0;
                let mut scroll = ScrollArea::vertical()
                    .id_salt(self.page.title())
                    .auto_shrink([false, false]);
                if scroll_to_top {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.page {
                        Page::Home => self.overview_page(ui),
                        Page::Devices => self.devices_page(ui),
                        Page::Share => self.share_page(ui),
                        Page::Settings => self.settings_page(ui),
                        Page::About => self.about_page(ui),
                    }
                    ui.add_space(24.0);
                });
                if scroll_to_top {
                    self.scroll_top_frames = self.scroll_top_frames.saturating_sub(1);
                }
            });
        self.show_toast(&ctx);
        self.show_about_dialogs(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.share.set_enabled(false);
        let _ = self.hotspot_tx.send(HotspotCommand::Shutdown);
    }
}

fn sync_theme(ctx: &egui::Context, preference: AppTheme) {
    ctx.set_theme(match preference {
        AppTheme::System => egui::ThemePreference::System,
        AppTheme::Light => egui::ThemePreference::Light,
        AppTheme::Dark => egui::ThemePreference::Dark,
    });
    let dark = match preference {
        AppTheme::System => ctx.system_theme() == Some(egui::Theme::Dark),
        AppTheme::Light => false,
        AppTheme::Dark => true,
    };
    set_active_dark(dark);
}

fn configure_look(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe-ui".into(), FontData::from_owned(bytes).into());
        if let Some(entries) = fonts.families.get_mut(&FontFamily::Proportional) {
            entries.insert(0, "segoe-ui".into());
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf") {
        fonts
            .font_data
            .insert("cascadia-mono".into(), FontData::from_owned(bytes).into());
        if let Some(entries) = fonts.families.get_mut(&FontFamily::Monospace) {
            entries.insert(0, "cascadia-mono".into());
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\simhei.ttf") {
        fonts
            .font_data
            .insert("orange-cjk".into(), FontData::from_owned(bytes).into());
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(entries) = fonts.families.get_mut(&family) {
                entries.push("orange-cjk".into());
            }
        }
    }
    ctx.set_fonts(fonts);

    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        set_active_dark(dark);
        let mut visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = PAPER.into();
        visuals.window_fill = WHITE.into();
        visuals.override_text_color = Some(INK.into());
        visuals.selection.bg_fill = SELECTION.into();
        visuals.selection.stroke = Stroke::new(1.0, ORANGE_DARK);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        visuals.widgets.inactive.bg_fill = WIDGET_INACTIVE.into();
        visuals.widgets.inactive.weak_bg_fill = WIDGET_INACTIVE.into();
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
        visuals.widgets.hovered.bg_fill = ORANGE_SOFT.into();
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ORANGE);
        visuals.widgets.active.bg_fill = WIDGET_ACTIVE.into();
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, ORANGE_DARK);
        visuals.widgets.open.bg_fill = ORANGE_SOFT.into();
        visuals.extreme_bg_color = WHITE.into();
        visuals.faint_bg_color = WIDGET_INACTIVE.into();

        let mut style = theme.default_style();
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(12.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(22.0, FontFamily::Proportional),
        );
        ctx.set_style_of(theme, style);
    }
    set_active_dark(false);
}

fn brand_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let cache_id = Id::unique("hot-orange-brand-texture");
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(cache_id))
        .unwrap_or_else(|| {
            let pixels = crate::tray::branded_icon_rgba(128);
            let image = egui::ColorImage::from_rgba_unmultiplied([128, 128], &pixels);
            let texture =
                ui.ctx()
                    .load_texture("hot-orange-brand-icon", image, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|data| data.insert_temp(cache_id, texture.clone()));
            texture
        });
    ui.painter_at(rect).image(
        texture.id(),
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

fn about_icon_box(
    ui: &mut egui::Ui,
    code: &str,
    size: f32,
    fill: impl Into<Color32>,
    foreground: impl Into<Color32>,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, size * 0.22, fill.into());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        code,
        FontId::new(size * 0.27, FontFamily::Monospace),
        foreground.into(),
    );
}

fn about_action_row(
    ui: &mut egui::Ui,
    code: &str,
    icon_fill: impl Into<Color32>,
    icon_color: impl Into<Color32>,
    title: &str,
    detail: &str,
    button_label: &str,
) -> bool {
    let mut clicked = false;
    Frame::new()
        .fill(WHITE.into())
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(11)
        .inner_margin(Margin::symmetric(16, 12))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(46.0);
            ui.horizontal(|ui| {
                about_icon_box(ui, code, 38.0, icon_fill, icon_color);
                ui.add_space(8.0);
                let text_width = (ui.available_width() - 136.0).max(180.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(text_width, 44.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.label(RichText::new(title).size(13.5).strong().color(INK));
                        ui.label(RichText::new(detail).size(11.0).color(MUTED));
                    },
                );
                ui.add_space((ui.available_width() - 118.0).max(0.0));
                let button = egui::Button::new(RichText::new(button_label).size(11.5).color(INK))
                    .fill(SURFACE_ALT)
                    .stroke(Stroke::new(1.0, LINE))
                    .corner_radius(7)
                    .min_size(Vec2::new(118.0, 34.0));
                if ui.add(button).clicked() {
                    clicked = true;
                }
            });
        });
    clicked
}

fn about_modal_frame() -> Frame {
    Frame::new()
        .fill(WHITE.into())
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(12)
        .inner_margin(Margin::same(0))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(55),
        })
}

fn about_modal_header(ui: &mut egui::Ui, code: &str, title: &str, detail: &str) -> bool {
    let mut close = false;
    Frame::new()
        .fill(TOP_BAR.into())
        .inner_margin(Margin::symmetric(18, 13))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                about_icon_box(ui, code, 36.0, ORANGE_SOFT, ORANGE_DARK);
                ui.add_space(8.0);
                let text_width = (ui.available_width() - 42.0).max(180.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(text_width, 40.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.label(RichText::new(title).size(14.5).strong().color(INK));
                        ui.label(RichText::new(detail).size(11.0).color(MUTED));
                    },
                );
                ui.add_space((ui.available_width() - 32.0).max(0.0));
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(20.0).color(MUTED))
                            .fill(Color32::TRANSPARENT)
                            .frame(false)
                            .min_size(Vec2::splat(32.0)),
                    )
                    .on_hover_text("关闭")
                    .clicked()
                {
                    close = true;
                }
            });
        });
    ui.add(egui::Separator::default().spacing(0.0));
    close
}

fn about_modal_footer(ui: &mut egui::Ui, note: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(note).size(10.5).color(MUTED));
        ui.add_space((ui.available_width() - 82.0).max(0.0));
        if ui
            .add(
                egui::Button::new(
                    RichText::new("关闭")
                        .size(12.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(ORANGE)
                .stroke(Stroke::new(1.0, ORANGE))
                .corner_radius(7)
                .min_size(Vec2::new(82.0, 32.0)),
            )
            .clicked()
        {
            close = true;
        }
    });
    close
}

fn card_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 2],
        blur: 10,
        spread: 0,
        color: Color32::from_black_alpha(14),
    }
}

fn section_card(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(WHITE.into())
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(12)
        .inner_margin(Margin::same(18))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(14.0).strong().color(INK));
            ui.add_space(11.0);
            contents(ui);
        });
}

fn metric_tile(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    detail: &str,
    accent: impl Into<Color32>,
) {
    let accent = accent.into();
    Frame::new()
        .fill(WHITE.into())
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(10)
        .inner_margin(Margin::same(15))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(92.0);
            ui.horizontal(|ui| {
                ui.painter()
                    .circle_filled(ui.cursor().min + Vec2::new(3.5, 9.0), 3.5, accent);
                ui.add_space(11.0);
                ui.label(RichText::new(label).size(11.0).color(MUTED));
            });
            ui.add_space(8.0);
            ui.label(RichText::new(value).size(22.0).strong().color(INK));
            ui.add_space(1.0);
            ui.label(RichText::new(detail).size(11.0).color(MUTED));
            ui.add_space(8.0);
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, 1.0, accent.gamma_multiply(0.55));
        });
}

fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(10.5).strong().color(MUTED));
    ui.add_space(2.0);
}

fn compact_button(ui: &mut egui::Ui, label: &str, primary: bool) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).color(if primary {
            Color32::WHITE
        } else {
            INK.into()
        }))
        .fill(if primary { ORANGE } else { SECONDARY_BUTTON })
        .stroke(Stroke::new(1.0, if primary { ORANGE } else { LINE }))
        .corner_radius(6)
        .min_size(Vec2::new(48.0, 28.0)),
    )
    .clicked()
}

fn guide_step(ui: &mut egui::Ui, number: &str, title: &str, detail: &str) {
    ui.horizontal(|ui| {
        Frame::new()
            .fill(ORANGE_SOFT.into())
            .corner_radius(7)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(32.0, 32.0),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            RichText::new(number)
                                .family(FontFamily::Monospace)
                                .size(11.0)
                                .strong()
                                .color(ORANGE_DARK),
                        );
                    },
                );
            });
        ui.add_space(5.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(12.5).strong().color(INK));
            ui.label(RichText::new(detail).size(11.0).color(MUTED));
        });
    });
}

fn link_node(
    ui: &mut egui::Ui,
    code: &str,
    title: &str,
    detail: &str,
    accent: impl Into<Color32>,
    active: bool,
) {
    let accent = accent.into();
    ui.horizontal(|ui| {
        Frame::new()
            .fill(if active {
                accent.gamma_multiply(0.12)
            } else {
                NODE_INACTIVE.into()
            })
            .corner_radius(8)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(38.0, 38.0),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            RichText::new(code)
                                .family(FontFamily::Monospace)
                                .size(10.0)
                                .strong()
                                .color(if active { accent } else { MUTED.into() }),
                        );
                    },
                );
            });
        ui.add_space(5.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(12.5).strong().color(INK));
            ui.label(RichText::new(detail).size(11.0).color(MUTED));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.painter()
                .circle_filled(ui.cursor().min + Vec2::new(2.0, 10.0), 3.0, accent);
            ui.add_space(7.0);
        });
    });
}

fn link_connector(ui: &mut egui::Ui, color: impl Into<Color32>) {
    let color = color.into();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x + 19.0, rect.min.y),
            egui::pos2(rect.min.x + 19.0, rect.max.y),
        ],
        Stroke::new(1.2, color.gamma_multiply(0.55)),
    );
}

fn notice_card(ui: &mut egui::Ui, title: &str, detail: &str, error: bool) {
    let fill: Color32 = if error {
        RED_SOFT.into()
    } else {
        ORANGE_SOFT.into()
    };
    let title_color: Color32 = if error {
        RED.into()
    } else {
        ORANGE_DARK.into()
    };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(
            1.0,
            if error { ERROR_BORDER } else { INFO_BORDER },
        ))
        .corner_radius(9)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(13.0).strong().color(title_color));
            ui.add_space(3.0);
            ui.label(RichText::new(detail).size(11.5).color(INK));
        });
}

fn step_row(ui: &mut egui::Ui, number: &str, title: &str, detail: &str) {
    ui.horizontal(|ui| {
        Frame::new()
            .fill(ORANGE_SOFT.into())
            .corner_radius(7)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(30.0, 30.0),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(RichText::new(number).strong().color(ORANGE_DARK));
                    },
                );
            });
        ui.add_space(5.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(12.5).strong().color(INK));
            ui.label(RichText::new(detail).size(11.5).color(MUTED));
        });
    });
    ui.add_space(8.0);
}

fn empty_card(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    button: Option<(&str, Page)>,
    page: &mut Page,
) {
    Frame::new()
        .fill(WHITE.into())
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(28, 34))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(title).size(18.0).strong().color(INK));
                ui.add_space(6.0);
                ui.label(RichText::new(detail).size(12.0).color(MUTED));
                if let Some((label, target)) = button {
                    ui.add_space(16.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
                                .fill(ORANGE)
                                .corner_radius(7),
                        )
                        .clicked()
                    {
                        *page = target;
                    }
                }
            });
        });
}

fn pill(ui: &mut egui::Ui, text: &str, fill: impl Into<Color32>, color: impl Into<Color32>) {
    let fill = fill.into();
    let color = color.into();
    Frame::new()
        .fill(fill)
        .corner_radius(6)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(color));
        });
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(11.0).strong().color(MUTED));
    ui.add_space(3.0);
}

/// 生成手机系统相机可识别的 WPA WiFi 配网二维码内容。
pub fn wifi_qr_payload(ssid: &str, password: &str) -> String {
    format!(
        "WIFI:T:WPA;S:{};P:{};H:false;;",
        escape_wifi_qr_field(ssid),
        escape_wifi_qr_field(password)
    )
}

fn escape_wifi_qr_field(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '\\' | ';' | ',' | ':' | '"') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn wifi_connect_qr(ui: &mut egui::Ui, payload: &str, size: f32) {
    ui.vertical(|ui| {
        ui.set_width(size);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("扫码连接 WiFi")
                    .size(10.5)
                    .strong()
                    .color(MUTED),
            );
        });
        ui.add_space(4.0);
        let (area, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 9.0, Color32::WHITE);
        painter.rect_stroke(area, 9.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let Ok(code) = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M) else {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                "二维码生成失败",
                FontId::proportional(10.0),
                RED.into(),
            );
            return;
        };
        let width = code.width();
        let quiet = 4usize;
        let total = (width + quiet * 2) as f32;
        let cell = (size - 10.0) / total;
        let origin = area.min + Vec2::splat(5.0 + quiet as f32 * cell);
        for (index, dark) in code.to_colors().into_iter().enumerate() {
            if dark == qrcode::types::Color::Dark {
                let x = (index % width) as f32;
                let y = (index / width) as f32;
                let minimum = origin + Vec2::new(x * cell, y * cell);
                let cell_rect = Rect::from_min_size(minimum, Vec2::splat(cell + 0.2));
                painter.rect_filled(cell_rect, 0.0, Color32::from_rgb(17, 24, 39));
            }
        }
    });
}

fn qr_card(ui: &mut egui::Ui, address: &str) {
    let size = 188.0;
    let (area, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 12.0, Color32::WHITE);
    painter.rect_stroke(area, 12.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let Ok(code) = QrCode::with_error_correction_level(address.as_bytes(), EcLevel::M) else {
        painter.text(
            area.center(),
            Align2::CENTER_CENTER,
            "地址过长",
            FontId::proportional(13.0),
            RED.into(),
        );
        return;
    };
    let width = code.width();
    let quiet = 4usize;
    let total = (width + quiet * 2) as f32;
    let cell = (size - 22.0) / total;
    let origin = area.min + Vec2::splat(11.0 + quiet as f32 * cell);
    for (index, dark) in code.to_colors().into_iter().enumerate() {
        if dark == qrcode::types::Color::Dark {
            let x = (index % width) as f32;
            let y = (index / width) as f32;
            let minimum = origin + Vec2::new(x * cell, y * cell);
            let cell_rect = Rect::from_min_size(minimum, Vec2::splat(cell + 0.25));
            painter.rect_filled(cell_rect, 0.0, DARK_CARD);
        }
    }
}

fn format_bytes(value: u64) -> String {
    if value < 1024 {
        return format!("{value} B");
    }
    let value = value as f64;
    let units = ["KB", "MB", "GB", "TB"];
    let mut size = value;
    let mut index = 0usize;
    while size >= 1024.0 && index < units.len() - 1 {
        size /= 1024.0;
        index += 1;
    }
    let power = [
        1024.0,
        1024.0 * 1024.0,
        1024.0 * 1024.0 * 1024.0,
        1024.0 * 1024.0 * 1024.0 * 1024.0,
    ];
    format!("{:.1} {}", value / power[index], units[index])
}

fn spawn_preview_hotspot(event_tx: Sender<HotspotEvent>, ssid: String) -> Sender<HotspotCommand> {
    let (command_tx, command_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = event_tx.send(HotspotEvent::Snapshot(HotspotSnapshot {
            running: true,
            transitional: false,
            ssid,
            client_count: 1,
            max_clients: 8,
            clients: vec![crate::model::HotspotClient {
                mac: "6A:2B:8C:10:5D:91".into(),
                ip: Some("192.168.137.24".into()),
                host_name: Some("演示手机".into()),
            }],
            upstream_name: "家庭 WiFi".into(),
            internet_access: true,
            wide_area_network: true,
            band_supported_24: true,
            band_supported_5: true,
            notice: None,
        }));
        while let Ok(command) = command_rx.recv() {
            if matches!(command, HotspotCommand::Shutdown) {
                break;
            }
        }
    });
    command_tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_qr_uses_the_standard_wpa_schema() {
        assert_eq!(
            wifi_qr_payload("Orange WiFi", "Pass123456"),
            "WIFI:T:WPA;S:Orange WiFi;P:Pass123456;H:false;;"
        );
    }

    #[test]
    fn wifi_qr_escapes_reserved_symbols_in_ssid_and_password() {
        assert_eq!(
            wifi_qr_payload(r#"Office;5G"#, r#"p:a,s\s"#),
            r#"WIFI:T:WPA;S:Office\;5G;P:p\:a\,s\\s;H:false;;"#
        );
    }
}
