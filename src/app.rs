use crate::autostart;
use crate::guard::{GuardAction, GuardNotice};
use crate::hotspot::{HotspotCommand, HotspotEvent, OperationNotice};
use crate::model::{AppTheme, BandPreference, DeviceBook, HotspotSnapshot, Settings};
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

// 左右两张概览侧卡共用外框高度；内高扣除 Frame 上下各 18 的内边距，保证两卡底边对齐。
const OVERVIEW_SIDE_PANEL_HEIGHT: f32 = 326.0;
const OVERVIEW_SIDE_PANEL_INNER_HEIGHT: f32 = OVERVIEW_SIDE_PANEL_HEIGHT - 36.0;

// 动效节奏参考 Argus：167ms 用于悬停与退出，250ms 用于导航选中与页面入场。
const MOTION_FAST: Duration = Duration::from_millis(167);
const MOTION_SLOW: Duration = Duration::from_millis(250);
const MOTION_PRESS: Duration = Duration::from_millis(100);
const MOTION_FRAME: Duration = Duration::from_millis(16);
const PAGE_ENTER_SHIFT: f32 = 32.0;

/// 单值动画状态；目标变化时从当前采样值重新起步，保证中途反向也连续。
#[derive(Clone, Copy)]
struct ScalarMotion {
    from: f32,
    to: f32,
    started: Instant,
    duration: Duration,
}

impl ScalarMotion {
    /// 创建已经停在目标值上的静止状态。
    fn settled(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            started: now,
            duration: Duration::ZERO,
        }
    }

    /// 按指定缓动函数计算当前进度下的插值。
    fn sample(&self, now: Instant, easing: fn(f32) -> f32) -> f32 {
        let progress = if self.duration.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.started).as_secs_f32()
                / self.duration.as_secs_f32())
            .min(1.0)
        };
        self.from + (self.to - self.from) * easing(progress)
    }

    /// 判断动画是否仍在推进，便于按帧请求重绘。
    fn running(&self, now: Instant) -> bool {
        !self.duration.is_zero() && now.saturating_duration_since(self.started) < self.duration
    }
}

/// 矩形动画状态，用于让导航选中下划线在标签之间平滑滑动。
#[derive(Clone, Copy)]
struct RectMotion {
    from: Rect,
    to: Rect,
    started: Instant,
    duration: Duration,
}

impl RectMotion {
    /// 创建已经停在目标矩形上的静止状态。
    fn settled(rect: Rect, now: Instant) -> Self {
        Self {
            from: rect,
            to: rect,
            started: now,
            duration: Duration::ZERO,
        }
    }

    /// 按指定缓动函数在起点与目标矩形之间插值。
    fn sample(&self, now: Instant, easing: fn(f32) -> f32) -> Rect {
        let progress = if self.duration.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.started).as_secs_f32()
                / self.duration.as_secs_f32())
            .min(1.0)
        };
        let t = easing(progress);
        let mix = |from: f32, to: f32| from + (to - from) * t;
        Rect::from_min_max(
            egui::pos2(
                mix(self.from.min.x, self.to.min.x),
                mix(self.from.min.y, self.to.min.y),
            ),
            egui::pos2(
                mix(self.from.max.x, self.to.max.x),
                mix(self.from.max.y, self.to.max.y),
            ),
        )
    }

    /// 判断矩形动画是否仍在推进。
    fn running(&self, now: Instant) -> bool {
        !self.duration.is_zero() && now.saturating_duration_since(self.started) < self.duration
    }
}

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

/// 按给定缓动函数把浮点动画推进到目标值，并在动画期间请求下一帧。
fn animate_scalar(
    ctx: &egui::Context,
    id: Id,
    target: f32,
    duration: Duration,
    easing: fn(f32) -> f32,
) -> f32 {
    let now = Instant::now();
    let mut motion = ctx
        .data(|data| data.get_temp::<ScalarMotion>(id))
        .unwrap_or_else(|| ScalarMotion::settled(target, now));
    if (motion.to - target).abs() > 0.001 {
        motion.from = motion.sample(now, easing);
        motion.to = target;
        motion.started = now;
        motion.duration = duration;
    }
    let value = motion.sample(now, easing);
    let running = motion.running(now);
    ctx.data_mut(|data| data.insert_temp(id, motion));
    if running {
        ctx.request_repaint_after(MOTION_FRAME);
    }
    value
}

/// 按给定缓动函数把矩形动画推进到目标位置，用于导航选中标记。
fn animate_rect(
    ctx: &egui::Context,
    id: Id,
    target: Rect,
    duration: Duration,
    easing: fn(f32) -> f32,
) -> Rect {
    let now = Instant::now();
    let mut motion = ctx
        .data(|data| data.get_temp::<RectMotion>(id))
        .unwrap_or_else(|| RectMotion::settled(target, now));
    if motion.to != target {
        motion.from = motion.sample(now, easing);
        motion.to = target;
        motion.started = now;
        motion.duration = duration;
    }
    let value = motion.sample(now, easing);
    let running = motion.running(now);
    ctx.data_mut(|data| data.insert_temp(id, motion));
    if running {
        ctx.request_repaint_after(MOTION_FRAME);
    }
    value
}

/// 使用 CSS cubic-bezier 语义求解缓动曲线，保证与 Argus 的 Fluent 节奏一致。
fn cubic_bezier_ease(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x == 0.0 || x == 1.0 {
        return x;
    }
    let sample = |a: f32, b: f32, t: f32| {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * a + 3.0 * inverse * t * t * b + t * t * t
    };
    let (mut low, mut high, mut t) = (0.0, 1.0, x);
    for _ in 0..12 {
        let current_x = sample(x1, x2, t);
        if (current_x - x).abs() < 0.0002 {
            break;
        }
        if current_x < x {
            low = t;
        } else {
            high = t;
        }
        t = (low + high) * 0.5;
    }
    sample(y1, y2, t)
}

/// Argus 的 Fluent 减速曲线：悬停、按压与入场淡变使用。
fn ease_out(t: f32) -> f32 {
    cubic_bezier_ease(0.1, 0.9, 0.2, 1.0, t)
}

/// Argus 的页面入场曲线：导航选中标记与页面滑动使用。
fn ease_enter(t: f32) -> f32 {
    cubic_bezier_ease(0.33, 1.0, 0.68, 1.0, t)
}

/// Argus 的加速退出曲线：提示条离场使用。
fn ease_in(t: f32) -> f32 {
    cubic_bezier_ease(0.7, 0.0, 1.0, 0.5, t)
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
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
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
    born: Instant,
    expires: Instant,
}

#[derive(Clone)]
struct DeviceDraft {
    alias: String,
    limit_kb_per_s: f32,
}

const MIN_LIMIT_KB_PER_S: f32 = 8.0;

/// 将界面输入换算为 QoS 参数；仅已限速设备允许返回 0 以执行取消操作。
fn limit_kbps_for_apply(limit_active: bool, limit_kb_per_s: f32) -> Option<u64> {
    if limit_active {
        return Some(0);
    }
    if !limit_kb_per_s.is_finite() || limit_kb_per_s < MIN_LIMIT_KB_PER_S {
        return None;
    }
    Some((limit_kb_per_s * 8.0).round() as u64)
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
    page_switched: Instant,
    page_direction: f32,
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
    pending_guard_device_key: Option<String>,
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
            page_switched: Instant::now(),
            page_direction: 1.0,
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
            pending_guard_device_key: None,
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
        let now = Instant::now();
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            born: now,
            expires: now + Duration::from_secs(seconds),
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

    /// 记录设备策略对应的稳定设备键，保证异步执行成功后按 MAC 回写界面状态。
    fn send_device_guard(
        &mut self,
        device_key: String,
        action: GuardAction,
        pending: &str,
    ) -> bool {
        if self.send_guard(action, pending) {
            self.pending_guard_device_key = Some(device_key);
            true
        } else {
            false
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
            let device_key = self.pending_guard_device_key.take();
            match notice.result {
                Ok(()) => {
                    self.accept_guard_success(&notice.action, device_key.as_deref());
                }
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
            .is_some_and(|toast| Instant::now() >= toast.expires + MOTION_FAST)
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

    fn accept_guard_success(&mut self, action: &GuardAction, device_key: Option<&str>) {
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
                let key = device_key.unwrap_or(ip);
                let memory = self.devices.devices.entry(key.to_owned()).or_default();
                memory.blocked = *blocked;
                self.persist_devices();
                self.notify(
                    if *blocked {
                        "禁止策略已写入 Windows 活动防火墙"
                    } else {
                        "已恢复该设备的联网"
                    },
                    ToastKind::Success,
                );
            }
            GuardAction::SetLimit { ip, kbps } => {
                let key = device_key.unwrap_or(ip);
                let entry = self.devices.devices.entry(key.to_owned()).or_default();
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

    /// 从概览卡片启动热点；热点已开启时仅提示状态，避免误触关闭共享。
    fn open_hotspot_from_overview(&mut self) {
        if self.snapshot.running {
            self.notify("热点已开启", ToastKind::Info);
            return;
        }
        if self.pending_hotspot.is_some() {
            return;
        }
        self.toggle_hotspot();
    }

    /// 切换页面并立即开始入场动画，避免新页面先静止一帧再跳动。
    fn navigate_to(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page_direction = if page > self.page { 1.0 } else { -1.0 };
        self.page_switched = Instant::now();
        self.scroll_top_frames = 12;
        self.page = page;
        self.last_page = page;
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
        let ctx = ui.ctx().clone();
        let mut next_page = None;
        let mut selected_underline = None;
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
                let hover = if !selected && response.hovered() {
                    1.0
                } else {
                    0.0
                };
                let hover = animate_scalar(
                    &ctx,
                    Id::unique(("top-nav-hover", page.title())),
                    hover,
                    MOTION_FAST,
                    ease_out,
                );
                let foreground: Color32 = if selected {
                    ORANGE_DARK.into()
                } else {
                    blend_color(MUTED.into(), INK.into(), hover)
                };
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    page.title(),
                    FontId::new(13.0, FontFamily::Proportional),
                    foreground,
                );
                if selected {
                    selected_underline = Some(Rect::from_min_max(
                        egui::pos2(rect.center().x - 15.0, rect.max.y - 3.0),
                        egui::pos2(rect.center().x + 15.0, rect.max.y),
                    ));
                }
                if response.clicked() {
                    next_page = Some(page);
                }
            }
            if let Some(target) = selected_underline {
                let underline = animate_rect(
                    &ctx,
                    Id::unique("orange-top-nav-indicator"),
                    target,
                    MOTION_SLOW,
                    ease_enter,
                );
                ui.painter().rect_filled(underline, 2.0, ORANGE);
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
        if let Some(page) = next_page {
            self.navigate_to(page);
        }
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
        let mut open_hotspot = false;
        let mut open_devices = false;
        let mut open_share = false;
        ui.columns(4, |columns| {
            open_hotspot = metric_tile(
                &mut columns[0],
                "hotspot",
                "无线热点",
                if running { "在线" } else { "离线" },
                if running {
                    &self.snapshot.ssid
                } else {
                    "点击下方按钮开启共享"
                },
                if running { ORANGE } else { MUTED },
                Some(ORANGE.into()),
            );
            open_devices = metric_tile(
                &mut columns[1],
                "devices",
                "已连接设备",
                &format!("{} 台", self.snapshot.client_count),
                &client_detail,
                PURPLE,
                Some(PURPLE.into()),
            );
            metric_tile(
                &mut columns[2],
                "upstream",
                "上游网络",
                if self.snapshot.internet_access {
                    "在线"
                } else {
                    "受限"
                },
                &upstream,
                GREEN,
                None,
            );
            open_share = metric_tile(
                &mut columns[3],
                "share",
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
                Some(CYAN.into()),
            );
        });
        if open_hotspot {
            self.open_hotspot_from_overview();
        }
        if open_devices {
            self.navigate_to(Page::Devices);
        }
        if open_share {
            self.navigate_to(Page::Share);
        }

        ui.add_space(14.0);
        let gap = 12.0;
        let left_width = ((ui.available_width() - gap) * 0.66).max(480.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, OVERVIEW_SIDE_PANEL_HEIGHT),
                Layout::top_down(Align::LEFT),
                |ui| self.hotspot_panel(ui),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(
                    (ui.available_width() - 2.0).max(260.0),
                    OVERVIEW_SIDE_PANEL_HEIGHT,
                ),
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
                ui.set_min_height(OVERVIEW_SIDE_PANEL_INNER_HEIGHT);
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
                        let (label, kind) = if running {
                            ("关闭热点", ActionButtonKind::Danger)
                        } else {
                            ("开启热点", ActionButtonKind::Primary)
                        };
                        let button = action_button(
                            ui,
                            "hotspot-toggle",
                            label,
                            ActionButtonSpec::new(kind)
                                .min_size(Vec2::new(112.0, 34.0))
                                .font_size(13.0),
                            self.pending_hotspot.is_none(),
                        );
                        if button.clicked() {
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
                        let qr_size = 136.0;
                        let qr_gap = 18.0;
                        let info_width = (ui.available_width() - qr_size - qr_gap).max(0.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(info_width, 0.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_width(info_width);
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
                                                "hotspot-password-visibility",
                                                if self.show_password {
                                                    "隐藏"
                                                } else {
                                                    "显示"
                                                },
                                                false,
                                            ) {
                                                self.show_password = !self.show_password;
                                            }
                                            if compact_button(
                                                ui,
                                                "hotspot-password-copy",
                                                "复制",
                                                true,
                                            ) {
                                                self.copy_text(
                                                    "热点密码",
                                                    self.saved.hotspot.passphrase.clone(),
                                                );
                                            }
                                        });
                                    });
                                });
                                ui.add_space(30.0);
                                // 连接提示放入 Wi-Fi 信息与二维码之间的空白区域，避免额外撑高左侧卡片。
                                Frame::new()
                                    .fill(SURFACE_ALT.into())
                                    .stroke(Stroke::new(1.0, BORDER_STRONG))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(12, 9))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(
                                                    "设备可搜索该 WiFi 名称并输入密码连接",
                                                )
                                                .size(12.0)
                                                .color(MUTED),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} / {} 台设备",
                                                            self.snapshot.client_count,
                                                            self.snapshot.max_clients
                                                        ))
                                                        .size(12.0)
                                                        .color(ORANGE_DARK),
                                                    );
                                                },
                                            );
                                        });
                                    });
                            },
                        );
                        ui.add_space(qr_gap);
                        wifi_connect_qr(ui, &wifi_qr, qr_size);
                    });
                } else {
                    let prompt_height = 50.0;
                    let top_gap = ((ui.available_height() - prompt_height) * 0.5).max(8.0);
                    ui.vertical_centered(|ui| {
                        ui.add_space(top_gap);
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
                ui.set_min_height(OVERVIEW_SIDE_PANEL_INNER_HEIGHT);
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
                    limit_kb_per_s: memory.limit_kbps as f32 / 8.0,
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
                                        &format!("限速 {:.1} KB/s", memory.limit_kbps as f32 / 8.0),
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
                            egui::DragValue::new(&mut draft.limit_kb_per_s)
                                .range(0.0..=12_500.0)
                                .speed(1.0)
                                .suffix(" KB/s"),
                        );
                        let has_ip = client.ip.is_some();
                        let limit_active = memory.limit_kbps > 0;
                        let limit_label = if limit_active {
                            "取消限速"
                        } else {
                            "应用限速"
                        };
                        let apply_limit = action_button(
                            ui,
                            ("device-apply-limit", key.as_str()),
                            limit_label,
                            ActionButtonSpec::new(ActionButtonKind::Secondary).corner_radius(6.0),
                            has_ip && self.pending_guard.is_none(),
                        )
                        .on_disabled_hover_text("Windows 尚未返回该设备的 IPv4 地址");
                        if apply_limit.clicked() {
                            if let Some(ip) = &client.ip {
                                match limit_kbps_for_apply(limit_active, draft.limit_kb_per_s) {
                                    Some(kbps) => {
                                        self.send_device_guard(
                                            key.clone(),
                                            GuardAction::SetLimit {
                                                ip: ip.clone(),
                                                kbps,
                                            },
                                            if limit_active {
                                                "等待管理员确认取消 QoS 限速…"
                                            } else {
                                                "等待管理员确认 QoS 限速…"
                                            },
                                        );
                                    }
                                    None => self
                                        .notify("限速不能低于 8 KB/s（64 Kbps）", ToastKind::Error),
                                }
                            }
                        }
                        let block_label = if memory.blocked {
                            "恢复联网"
                        } else {
                            "禁止联网"
                        };
                        let block_button = action_button(
                            ui,
                            ("device-block", key.as_str()),
                            block_label,
                            ActionButtonSpec::new(if memory.blocked {
                                ActionButtonKind::SuccessSoft
                            } else {
                                ActionButtonKind::DangerSoft
                            })
                            .corner_radius(6.0),
                            has_ip && self.pending_guard.is_none(),
                        );
                        if block_button.clicked() {
                            if let Some(ip) = &client.ip {
                                self.send_device_guard(
                                    key.clone(),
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
                            if action_button(
                                ui,
                                "share-toggle",
                                "关闭互传",
                                ActionButtonSpec::new(ActionButtonKind::DangerSoft)
                                    .min_size(Vec2::new(108.0, 36.0)),
                                self.pending_guard.is_none(),
                            )
                            .clicked()
                            {
                                self.end_share();
                            }
                        } else if action_button(
                            ui,
                            "share-toggle",
                            "开启互传",
                            ActionButtonSpec::new(ActionButtonKind::Primary)
                                .min_size(Vec2::new(108.0, 36.0)),
                            self.pending_guard.is_none() && self.share_server_error.is_none(),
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
                                    if action_button(
                                        ui,
                                        "share-copy-address",
                                        "复制地址",
                                        ActionButtonSpec::new(ActionButtonKind::Soft)
                                            .corner_radius(6.0),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        self.copy_text("互传地址", address.to_owned());
                                    }
                                    if action_button(
                                        ui,
                                        "share-refresh-qr",
                                        "刷新二维码",
                                        ActionButtonSpec::new(ActionButtonKind::Secondary)
                                            .corner_radius(6.0),
                                        true,
                                    )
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
                if action_button(
                    ui,
                    "share-apply-folder",
                    "应用目录",
                    ActionButtonSpec::new(ActionButtonKind::Secondary).corner_radius(9.0),
                    true,
                )
                .clicked()
                {
                    self.save_share_folder();
                }
                if action_button(
                    ui,
                    "share-open-folder",
                    "打开文件夹",
                    ActionButtonSpec::new(ActionButtonKind::Secondary).corner_radius(9.0),
                    true,
                )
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
                        let theme_button = action_button(
                            ui,
                            ("theme-choice", theme.label()),
                            theme.label(),
                            ActionButtonSpec::new(ActionButtonKind::Choice(selected))
                                .min_size(Vec2::new(76.0, 34.0)),
                            true,
                        );
                        if theme_button.clicked() && !selected {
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
                if action_button(
                    ui,
                    "random-hotspot-password",
                    "随机生成",
                    ActionButtonSpec::new(ActionButtonKind::Secondary),
                    true,
                )
                .clicked()
                {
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
                        if action_button(
                            ui,
                            "restore-default-settings",
                            "恢复默认设置",
                            ActionButtonSpec::new(ActionButtonKind::DangerSoft)
                                .min_size(Vec2::new(118.0, 34.0))
                                .corner_radius(8.0),
                            true,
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
                    if action_button(
                        ui,
                        "exit-application",
                        "退出应用",
                        ActionButtonSpec::new(ActionButtonKind::DangerSoft)
                            .min_size(Vec2::new(102.0, 36.0))
                            .corner_radius(8.0),
                        true,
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
                        if action_button(
                            ui,
                            "open-repository-root",
                            "↗",
                            ActionButtonSpec::new(ActionButtonKind::GhostAccent)
                                .min_size(Vec2::splat(34.0))
                                .font_size(17.0),
                            true,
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
                        if action_button(
                            ui,
                            ("repository-link", label),
                            label,
                            ActionButtonSpec::new(ActionButtonKind::Secondary)
                                .min_size(Vec2::new(104.0, 32.0)),
                            true,
                        )
                        .clicked()
                        {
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
                        if action_button(
                            ui,
                            "check-for-updates",
                            label,
                            ActionButtonSpec::new(ActionButtonKind::Secondary)
                                .min_size(Vec2::new(92.0, 32.0)),
                            !checking,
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
                        if action_button(
                            ui,
                            "open-release-page",
                            "打开发布页面",
                            ActionButtonSpec::new(ActionButtonKind::Soft)
                                .min_size(Vec2::new(112.0, 32.0)),
                            true,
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
                        if action_button(
                            ui,
                            "open-releases-page",
                            "打开 Releases 页面",
                            ActionButtonSpec::new(ActionButtonKind::Secondary)
                                .min_size(Vec2::new(132.0, 32.0)),
                            true,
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
        let now = Instant::now();
        let enter = (now.saturating_duration_since(toast.born).as_secs_f32()
            / MOTION_SLOW.as_secs_f32())
        .min(1.0);
        let leave = (now.saturating_duration_since(toast.expires).as_secs_f32()
            / MOTION_FAST.as_secs_f32())
        .min(1.0);
        if enter < 1.0 || leave < 1.0 {
            ctx.request_repaint_after(MOTION_FRAME);
        }
        let entered = ease_out(enter);
        let leaving = ease_in(leave);
        egui::Area::new(Id::unique("orange-hotspot-toast"))
            .order(Order::Foreground)
            // 入场时从下方 16 像素上移；离场时向左滑出 24 像素并淡出。
            .anchor(
                Align2::RIGHT_TOP,
                Vec2::new(-24.0 - leaving * 24.0, 72.0 + (1.0 - entered) * 16.0),
            )
            .show(ctx, |ui| {
                ui.set_opacity(entered * (1.0 - leaving));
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
            self.page_direction = if self.page > self.last_page {
                1.0
            } else {
                -1.0
            };
            self.page_switched = Instant::now();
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

        // 顶部导航可能在本帧切换页面，因此在导航绘制完成后计算本次入场位移。
        let page_progress =
            (self.page_switched.elapsed().as_secs_f32() / MOTION_SLOW.as_secs_f32()).min(1.0);
        let page_shift = if page_progress < 1.0 {
            ctx.request_repaint_after(MOTION_FRAME);
            (1.0 - ease_enter(page_progress)) * self.page_direction * PAGE_ENTER_SHIFT
        } else {
            0.0
        };

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(PAPER.into())
                    .inner_margin(Margin::symmetric(24, 16)),
            )
            .show(ui, |ui| {
                // 与 Argus 的页面入场一致：不淡变，只沿导航方向滑入 32 像素。
                let transform =
                    egui::emath::TSTransform::from_translation(Vec2::new(page_shift, 0.0));
                ui.with_visual_transform(transform, |ui| {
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
                if action_button(
                    ui,
                    ("about-action", button_label),
                    button_label,
                    ActionButtonSpec::new(ActionButtonKind::Secondary)
                        .min_size(Vec2::new(118.0, 34.0))
                        .font_size(11.5),
                    true,
                )
                .clicked()
                {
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
                if action_button(
                    ui,
                    ("modal-close-icon", title),
                    "×",
                    ActionButtonSpec::new(ActionButtonKind::GhostDanger)
                        .min_size(Vec2::splat(32.0))
                        .font_size(20.0)
                        .corner_radius(6.0),
                    true,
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
        if action_button(
            ui,
            ("modal-footer-close", note),
            "关闭",
            ActionButtonSpec::new(ActionButtonKind::Primary).min_size(Vec2::new(82.0, 32.0)),
            true,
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
    id_salt: &'static str,
    label: &str,
    value: &str,
    detail: &str,
    accent: impl Into<Color32>,
    hover_accent: Option<Color32>,
) -> bool {
    let accent = accent.into();
    let surface: Color32 = WHITE.into();
    let line: Color32 = LINE.into();
    // 卡片内部最小高度为 92，加上下各 15 内边距后固定为 122，供交互区域精确命中。
    const TILE_HEIGHT: f32 = 122.0;
    let response = hover_accent.map(|hover_accent| {
        let rect = Rect::from_min_size(
            ui.cursor().min,
            Vec2::new(ui.available_width(), TILE_HEIGHT),
        );
        let response = ui.interact(
            rect,
            Id::unique(("overview_metric_tile", id_salt)),
            Sense::click(),
        );
        (
            response.on_hover_cursor(egui::CursorIcon::PointingHand),
            hover_accent,
        )
    });
    let (hover, press) = if let Some((response, _)) = response.as_ref() {
        (
            animate_scalar(
                ui.ctx(),
                Id::unique(("overview-metric-hover", id_salt)),
                if response.hovered() { 1.0 } else { 0.0 },
                MOTION_FAST,
                ease_out,
            ),
            animate_scalar(
                ui.ctx(),
                Id::unique(("overview-metric-press", id_salt)),
                if response.is_pointer_button_down_on() {
                    1.0
                } else {
                    0.0
                },
                MOTION_PRESS,
                ease_out,
            ),
        )
    } else {
        (0.0, 0.0)
    };
    let (fill, stroke_color) = match response.as_ref().map(|(_, accent)| *accent) {
        Some(hover_accent) => {
            let dark = ACTIVE_DARK.load(Ordering::Relaxed);
            let fill_weight = if dark { 0.18 } else { 0.12 };
            let stroke_weight = if dark { 0.60 } else { 0.55 };
            (
                blend_color(surface, hover_accent, fill_weight * hover + 0.05 * press),
                blend_color(line, hover_accent, stroke_weight * hover + 0.15 * press),
            )
        }
        None => (surface, line),
    };
    let glow = (0.55 + 0.45 * hover + 0.15 * press).min(1.0);
    let dot_radius = 3.5 + 0.5 * hover + 0.2 * press;
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_color))
        .corner_radius(10)
        .inner_margin(Margin::same(15))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(92.0);
            ui.horizontal(|ui| {
                ui.painter().circle_filled(
                    ui.cursor().min + Vec2::new(3.5, 9.0),
                    dot_radius,
                    accent,
                );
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
                .rect_filled(rect, 1.0, accent.gamma_multiply(glow));
        });
    response.is_some_and(|(response, _)| response.clicked())
}

/// 按权重把强调色混入基色，为概览卡片生成主题适配的不透明悬停色。
fn blend_color(base: Color32, accent: Color32, accent_weight: f32) -> Color32 {
    /// 混合单个 RGB 通道并限制在有效范围内。
    fn mix_channel(base: u8, accent: u8, accent_weight: f32) -> u8 {
        (base as f32 + (accent as f32 - base as f32) * accent_weight)
            .round()
            .clamp(0.0, 255.0) as u8
    }

    Color32::from_rgb(
        mix_channel(base.r(), accent.r(), accent_weight),
        mix_channel(base.g(), accent.g(), accent_weight),
        mix_channel(base.b(), accent.b(), accent_weight),
    )
}

fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(10.5).strong().color(MUTED));
    ui.add_space(2.0);
}

#[derive(Clone, Copy)]
enum ActionButtonKind {
    Primary,
    Secondary,
    Soft,
    Danger,
    DangerSoft,
    SuccessSoft,
    GhostAccent,
    GhostDanger,
    Choice(bool),
}

#[derive(Clone, Copy)]
struct ActionButtonSpec {
    kind: ActionButtonKind,
    min_size: Vec2,
    font_size: f32,
    corner_radius: f32,
}

impl ActionButtonSpec {
    fn new(kind: ActionButtonKind) -> Self {
        Self {
            kind,
            min_size: Vec2::new(0.0, 32.0),
            font_size: 12.0,
            corner_radius: 7.0,
        }
    }

    fn min_size(mut self, min_size: Vec2) -> Self {
        self.min_size = min_size;
        self
    }

    fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    fn corner_radius(mut self, corner_radius: f32) -> Self {
        self.corner_radius = corner_radius;
        self
    }
}

/// 绘制带 167ms 悬停渐变和 100ms 按压反馈的统一按钮，保证禁用状态不响应。
fn action_button(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    spec: ActionButtonSpec,
    enabled: bool,
) -> egui::Response {
    let hover_id = Id::unique(("action-button-hover", &id_salt));
    let press_id = Id::unique(("action-button-press", &id_salt));
    ui.add_enabled_ui(enabled, |ui| {
        if !enabled {
            ui.multiply_opacity(0.52);
        }
        let font = FontId::new(spec.font_size, FontFamily::Proportional);
        let measured = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font.clone(), INK.into());
        let desired = Vec2::new(
            (measured.size().x + 28.0).max(spec.min_size.x),
            (measured.size().y + 12.0).max(spec.min_size.y),
        );
        let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let hover = animate_scalar(
            ui.ctx(),
            hover_id,
            if hovered { 1.0 } else { 0.0 },
            MOTION_FAST,
            ease_out,
        );
        let press = animate_scalar(
            ui.ctx(),
            press_id,
            if pressed { 1.0 } else { 0.0 },
            MOTION_PRESS,
            ease_out,
        );
        let (fill, stroke, text_color) = action_button_colors(spec.kind, hover, press);
        ui.painter().rect(
            rect,
            spec.corner_radius,
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        if response.has_focus() && enabled {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                spec.corner_radius + 1.0,
                Stroke::new(1.0, ORANGE),
                StrokeKind::Outside,
            );
        }
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font, text_color);
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, text_color);
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        response
    })
    .inner
}

/// 根据按钮语义和动画进度生成填充、边框与文字颜色，保证深浅主题下都有明确反馈。
fn action_button_colors(
    kind: ActionButtonKind,
    hover: f32,
    press: f32,
) -> (Color32, Color32, Color32) {
    let hover = hover.clamp(0.0, 1.0);
    let press = press.clamp(0.0, 1.0);
    let orange: Color32 = ORANGE.into();
    let orange_dark: Color32 = ORANGE_DARK.into();
    let orange_soft: Color32 = ORANGE_SOFT.into();
    let red: Color32 = RED.into();
    let red_soft: Color32 = RED_SOFT.into();
    let green: Color32 = GREEN.into();
    let green_soft: Color32 = GREEN_SOFT.into();
    let surface_alt: Color32 = SURFACE_ALT.into();
    let line: Color32 = LINE.into();
    let ink: Color32 = INK.into();
    let muted: Color32 = MUTED.into();
    match kind {
        ActionButtonKind::Primary => {
            let pressed = blend_color(orange, Color32::from_rgb(15, 23, 34), 0.14 * press);
            (
                blend_color(pressed, Color32::WHITE, 0.12 * hover),
                blend_color(orange, Color32::WHITE, 0.30 * hover),
                Color32::WHITE,
            )
        }
        ActionButtonKind::Secondary => (
            blend_color(surface_alt, orange, 0.12 * hover + 0.10 * press),
            blend_color(line, orange, 0.60 * hover + 0.30 * press),
            ink,
        ),
        ActionButtonKind::Soft => (
            blend_color(orange_soft, orange, 0.08 * hover + 0.10 * press),
            blend_color(INFO_BORDER.into(), orange, 0.55 * hover + 0.35 * press),
            orange_dark,
        ),
        ActionButtonKind::Danger => {
            let base = red.gamma_multiply(0.75);
            let hovered = blend_color(base, Color32::from_rgb(72, 12, 18), 0.10 * hover);
            (
                blend_color(hovered, Color32::from_rgb(15, 23, 34), 0.15 * press),
                blend_color(base, Color32::WHITE, 0.34 * hover),
                Color32::WHITE,
            )
        }
        ActionButtonKind::DangerSoft => (
            blend_color(red_soft, red, 0.12 * hover + 0.10 * press),
            blend_color(ERROR_BORDER.into(), red, 0.65 * hover + 0.25 * press),
            red,
        ),
        ActionButtonKind::SuccessSoft => (
            blend_color(green_soft, green, 0.10 * hover + 0.10 * press),
            blend_color(green_soft, green, 0.42 + 0.40 * hover + 0.18 * press),
            green,
        ),
        ActionButtonKind::GhostAccent => {
            let overlay = blend_color(orange_soft, orange, 0.16 * press);
            (
                with_color_opacity(overlay, hover.max(press)),
                with_color_opacity(orange, 0.28 * hover),
                orange_dark,
            )
        }
        ActionButtonKind::GhostDanger => {
            let overlay = blend_color(red_soft, red, 0.14 * press);
            (
                with_color_opacity(overlay, hover.max(press)),
                with_color_opacity(red, 0.26 * hover),
                blend_color(muted, red, hover),
            )
        }
        ActionButtonKind::Choice(selected) => {
            if selected {
                (
                    blend_color(orange_soft, orange, 0.06 * hover + 0.08 * press),
                    blend_color(
                        blend_color(orange, Color32::WHITE, 0.28 * hover),
                        Color32::from_rgb(15, 23, 34),
                        0.12 * press,
                    ),
                    orange_dark,
                )
            } else {
                (
                    blend_color(surface_alt, orange, 0.10 * hover + 0.10 * press),
                    blend_color(line, orange, 0.55 * hover + 0.30 * press),
                    blend_color(ink, orange_dark, 0.35 * hover),
                )
            }
        }
    }
}

/// 保留颜色 RGB，仅按比例调整 Alpha，用于透明图标按钮的悬停底色。
fn with_color_opacity(color: Color32, opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * opacity.clamp(0.0, 1.0)).round() as u8,
    )
}

fn compact_button(ui: &mut egui::Ui, id_salt: &'static str, label: &str, primary: bool) -> bool {
    action_button(
        ui,
        id_salt,
        label,
        ActionButtonSpec::new(if primary {
            ActionButtonKind::Primary
        } else {
            ActionButtonKind::Secondary
        })
        .min_size(Vec2::new(48.0, 28.0))
        .font_size(11.5)
        .corner_radius(6.0),
        true,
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
                    if action_button(
                        ui,
                        "empty-card-action",
                        label,
                        ActionButtonSpec::new(ActionButtonKind::Primary)
                            .min_size(Vec2::new(108.0, 34.0)),
                        true,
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

    #[test]
    fn invalid_limit_input_is_not_converted_to_cancel_action() {
        assert_eq!(limit_kbps_for_apply(false, 1.0), None);
        assert_eq!(limit_kbps_for_apply(false, 7.9), None);
        assert_eq!(limit_kbps_for_apply(false, 8.0), Some(64));
        assert_eq!(limit_kbps_for_apply(true, 1.0), Some(0));
    }

    #[test]
    fn argus_motion_curves_keep_endpoints_and_direction() {
        for ease in [ease_out, ease_enter, ease_in] {
            assert!((ease(0.0) - 0.0).abs() < 0.0001);
            assert!((ease(1.0) - 1.0).abs() < 0.0001);
        }
        assert!(ease_out(0.5) > 0.5);
        assert!(ease_enter(0.5) > 0.5);
        assert!(ease_in(0.5) < 0.5);
    }

    #[test]
    fn action_button_variants_have_visible_hover_and_press_feedback() {
        let kinds = [
            ActionButtonKind::Primary,
            ActionButtonKind::Secondary,
            ActionButtonKind::Soft,
            ActionButtonKind::Danger,
            ActionButtonKind::DangerSoft,
            ActionButtonKind::SuccessSoft,
            ActionButtonKind::GhostAccent,
            ActionButtonKind::GhostDanger,
            ActionButtonKind::Choice(false),
            ActionButtonKind::Choice(true),
        ];
        for kind in kinds {
            let rest = action_button_colors(kind, 0.0, 0.0);
            let hovered = action_button_colors(kind, 1.0, 0.0);
            let pressed = action_button_colors(kind, 1.0, 1.0);
            assert_ne!(rest.0, hovered.0, "hover fill did not change");
            assert_ne!(hovered.0, pressed.0, "press fill did not change");
            assert_ne!(rest.1, hovered.1, "hover border did not change");
        }
    }

    #[test]
    fn danger_button_stays_red_with_readable_white_text() {
        let (fill, _, text) = action_button_colors(ActionButtonKind::Danger, 0.0, 0.0);
        assert!(fill.r() > fill.g().saturating_add(60));
        assert!(fill.r() > fill.b().saturating_add(60));
        assert_eq!(text, Color32::WHITE);
        let (hover, _, _) = action_button_colors(ActionButtonKind::Danger, 1.0, 0.0);
        assert!(hover.r() > hover.g().saturating_add(60));
    }

    fn run_action_button_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        enabled: bool,
    ) -> (bool, bool, bool, Rect) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(400.0, 180.0),
            )),
            focused: true,
            events,
            ..Default::default()
        };
        let mut state = (false, false, false, Rect::NOTHING);
        let output = ctx.run_ui(input, |root_ui| {
            egui::CentralPanel::default().show(root_ui, |ui| {
                let response = action_button(
                    ui,
                    "test-action-button",
                    "测试按钮",
                    ActionButtonSpec::new(ActionButtonKind::Primary),
                    enabled,
                );
                state = (
                    response.hovered(),
                    response.clicked(),
                    response.is_pointer_button_down_on(),
                    response.rect,
                );
            });
        });
        output.drop_without_applying_deltas();
        state
    }

    #[test]
    fn action_button_handles_hover_press_and_click() {
        let ctx = egui::Context::default();
        let (_, _, _, rect) = run_action_button_frame(&ctx, Vec::new(), true);
        let center = rect.center();
        let modifiers = egui::Modifiers::default();

        let (hovered, clicked, pressed, _) =
            run_action_button_frame(&ctx, vec![egui::Event::PointerMoved(center)], true);
        assert!(hovered);
        assert!(!clicked);
        assert!(!pressed);

        let (_, _, pressed, _) = run_action_button_frame(
            &ctx,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            }],
            true,
        );
        assert!(pressed);

        let (_, clicked, _, _) = run_action_button_frame(
            &ctx,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            }],
            true,
        );
        assert!(clicked);
    }

    #[test]
    fn disabled_action_button_never_reports_hover_press_or_click() {
        let ctx = egui::Context::default();
        let (_, _, _, rect) = run_action_button_frame(&ctx, Vec::new(), false);
        let center = rect.center();
        let modifiers = egui::Modifiers::default();
        let (hovered, _, pressed, _) =
            run_action_button_frame(&ctx, vec![egui::Event::PointerMoved(center)], false);
        assert!(!hovered);
        assert!(!pressed);

        let (_, clicked, _, _) = run_action_button_frame(
            &ctx,
            vec![
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers,
                },
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers,
                },
            ],
            false,
        );
        assert!(!clicked);
    }
}
