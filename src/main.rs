#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use orange_hotspot::app::OrangeHotspotApp;
use orange_hotspot::guard;
use orange_hotspot::hotspot::{spawn_hotspot_worker, HotspotCommand, HotspotEvent};
use std::sync::mpsc;
use std::time::Duration;

fn main() {
    if let Some(exit_code) = guard::try_run_helper() {
        std::process::exit(exit_code);
    }
    if std::env::args_os().any(|argument| argument == "--diagnose-hotspot") {
        std::process::exit(run_hotspot_diagnostic());
    }
    if std::env::args_os().any(|argument| argument == "--diagnose-tethering-timeout") {
        let code = match orange_hotspot::hotspot::verify_timeout_control() {
            Ok(summary) => {
                println!("{summary}");
                0
            }
            Err(error) => {
                eprintln!("{error:#}");
                1
            }
        };
        std::process::exit(code);
    }
    if std::env::args_os().any(|argument| argument == "--clipboard-check") {
        let code = match orange_hotspot::clipboard::set_text("热橙剪贴板测试 123") {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("剪贴板写入失败：{error}");
                1
            }
        };
        std::process::exit(code);
    }
    if let Some(path) = std::env::args_os().find_map(|argument| {
        argument
            .to_str()
            .and_then(|argument| argument.strip_prefix("--export-icon="))
            .map(std::path::PathBuf::from)
    }) {
        let pixels = orange_hotspot::tray::branded_icon_rgba(256);
        let code = image::RgbaImage::from_raw(256, 256, pixels)
            .ok_or_else(|| "无法创建 RGBA 图标缓冲区".to_owned())
            .and_then(|image| image.save(&path).map_err(|error| error.to_string()));
        match code {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("导出图标失败：{error}");
                std::process::exit(1);
            }
        }
    }
    if let Some(enabled) = std::env::args_os().find_map(|argument| {
        if argument == "--autostart-enable" {
            Some(true)
        } else if argument == "--autostart-disable" {
            Some(false)
        } else {
            None
        }
    }) {
        std::process::exit(run_autostart_diagnostic(enabled));
    }
    if std::env::args_os().any(|argument| argument == "--check-update") {
        let code = match orange_hotspot::updater::check_for_update() {
            Ok(info) => {
                println!(
                    "current=v{} latest=v{} update={} release={}",
                    info.current_version, info.latest_version, info.has_update, info.release_url
                );
                0
            }
            Err(error) => {
                eprintln!("{error}");
                2
            }
        };
        std::process::exit(code);
    }

    let arguments: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let preview = arguments.iter().any(|argument| argument == "--ui-preview");
    let single_instance = match orange_hotspot::platform::acquire_single_instance() {
        Ok(Some(guard)) => Some(guard),
        Ok(None) => {
            let _ = orange_hotspot::platform::activate_existing_instance(
                std::time::Duration::from_secs(8),
            );
            return;
        }
        Err(error) => {
            let _ = orange_hotspot::storage::Store::open()
                .map(|store| store.append_log(&format!("创建单实例保护失败: {error:#}")));
            None
        }
    };

    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("热橙")
        .with_inner_size([1120.0, 760.0])
        .with_min_inner_size([920.0, 640.0])
        .with_icon(eframe::egui::IconData {
            rgba: orange_hotspot::tray::branded_icon_rgba(64),
            width: 64,
            height: 64,
        });
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    if let Some(page) = arguments.iter().find_map(|argument| {
        argument
            .to_str()
            .and_then(|argument| argument.strip_prefix("--ui-preview-page="))
    }) {
        std::env::set_var("ORANGE_HOTSPOT_PREVIEW_PAGE", page);
    }
    if let Some(theme) = arguments.iter().find_map(|argument| {
        argument
            .to_str()
            .and_then(|argument| argument.strip_prefix("--ui-preview-theme="))
    }) {
        std::env::set_var("ORANGE_HOTSPOT_PREVIEW_THEME", theme);
    }
    if let Some(dialog) = arguments.iter().find_map(|argument| {
        argument
            .to_str()
            .and_then(|argument| argument.strip_prefix("--ui-preview-dialog="))
    }) {
        std::env::set_var("ORANGE_HOTSPOT_PREVIEW_DIALOG", dialog);
    }
    if let Some(toast) = arguments.iter().find_map(|argument| {
        argument
            .to_str()
            .and_then(|argument| argument.strip_prefix("--ui-preview-toast="))
    }) {
        std::env::set_var("ORANGE_HOTSPOT_PREVIEW_TOAST", toast);
    }
    let result = eframe::run_native(
        "热橙",
        options,
        Box::new(move |cc| {
            let app = if preview {
                OrangeHotspotApp::new_preview(cc, single_instance)
            } else {
                OrangeHotspotApp::new(cc, single_instance)
            };
            Ok(Box::new(app))
        }),
    );
    if let Err(error) = result {
        let _ = orange_hotspot::storage::Store::open()
            .map(|store| store.append_log(&format!("启动界面失败: {error}")));
        std::process::exit(1);
    }
}

/// 写入或移除当前用户的启动项，供安装后集成测试使用。
fn run_autostart_diagnostic(enabled: bool) -> i32 {
    let result = std::env::current_exe()
        .map_err(anyhow::Error::from)
        .and_then(|executable| orange_hotspot::autostart::set_enabled(enabled, &executable));
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("开机启动诊断失败：{error:#}");
            1
        }
    }
}

/// 以只读方式读取一次 Windows 移动热点能力，供安装后诊断使用。
fn run_hotspot_diagnostic() -> i32 {
    let (event_tx, event_rx) = mpsc::channel();
    let command_tx = spawn_hotspot_worker(event_tx);
    let snapshot = loop {
        match event_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(HotspotEvent::Snapshot(snapshot)) => break Some(snapshot),
            Ok(HotspotEvent::Notice(_)) => continue,
            Err(_) => break None,
        }
    };
    let _ = command_tx.send(HotspotCommand::Shutdown);
    match snapshot {
        Some(snapshot) => {
            println!(
                "running={} transitional={} clients={} max_clients={} upstream={} internet={} wlan={} band24={} band5={} notice={:?}",
                snapshot.running,
                snapshot.transitional,
                snapshot.client_count,
                snapshot.max_clients,
                snapshot.upstream_name,
                snapshot.internet_access,
                snapshot.wide_area_network,
                snapshot.band_supported_24,
                snapshot.band_supported_5,
                snapshot.notice
            );
            if snapshot.notice.is_some() {
                2
            } else {
                0
            }
        }
        None => {
            eprintln!("Windows 热点诊断超时");
            3
        }
    }
}
