use crate::model::{BandPreference, HotspotClient, HotspotConfig, HotspotSnapshot};
use anyhow::{anyhow, Context, Result};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{RuntimeType, HSTRING};
use windows::Networking::Connectivity::{
    ConnectionProfile, NetworkConnectivityLevel, NetworkInformation,
};
use windows::Networking::HostNameType;
use windows::Networking::NetworkOperators::{
    NetworkOperatorTetheringAccessPointConfiguration, NetworkOperatorTetheringManager,
    TetheringCapability, TetheringOperationStatus, TetheringOperationalState, TetheringWiFiBand,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows_future::{IAsyncAction, IAsyncOperation};

#[derive(Debug)]
pub enum HotspotCommand {
    Start(HotspotConfig),
    Stop,
    Apply(HotspotConfig),
    Shutdown,
}

#[derive(Debug)]
pub struct OperationNotice {
    pub title: String,
    pub error: Option<String>,
}

#[derive(Debug)]
pub enum HotspotEvent {
    Snapshot(HotspotSnapshot),
    Notice(OperationNotice),
}

/// 在独立 MTA 线程中运行 WinRT 热点服务，避免阻塞界面线程。
pub fn spawn_hotspot_worker(event_tx: Sender<HotspotEvent>) -> Sender<HotspotCommand> {
    let (command_tx, command_rx) = mpsc::channel();
    thread::Builder::new()
        .name("hotspot-winrt".into())
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut timeout_guard = WindowsTimeoutGuard::default();
            let initial = collect_snapshot();
            if initial.running {
                if let Err(error) = timeout_guard.suppress() {
                    let _ = event_tx.send(timeout_guard_warning(error));
                }
            }
            let _ = event_tx.send(HotspotEvent::Snapshot(initial));
            let mut guard_warning_sent = false;

            loop {
                let command = match command_rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => {
                        let snapshot = collect_snapshot();
                        if snapshot.running && !timeout_guard.is_suppressed() {
                            match timeout_guard.suppress() {
                                Ok(()) => guard_warning_sent = false,
                                Err(error) if !guard_warning_sent => {
                                    guard_warning_sent = true;
                                    let _ = event_tx.send(timeout_guard_warning(error));
                                }
                                Err(_) => {}
                            }
                        } else if !snapshot.running {
                            timeout_guard.restore();
                        }
                        let _ = event_tx.send(HotspotEvent::Snapshot(snapshot));
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        let _ = stop_current();
                        timeout_guard.restore();
                        break;
                    }
                };

                match command {
                    HotspotCommand::Start(config) => {
                        let result = timeout_guard
                            .suppress()
                            .and_then(|_| start_hotspot(&config));
                        if result.is_err()
                            && !snapshot_inner()
                                .map(|snapshot| snapshot.running)
                                .unwrap_or(false)
                        {
                            timeout_guard.restore();
                        }
                        send_notice_and_snapshot(&event_tx, "热点已启动", result);
                    }
                    HotspotCommand::Stop => {
                        let result = stop_current();
                        if result.is_ok()
                            || !snapshot_inner()
                                .map(|snapshot| snapshot.running)
                                .unwrap_or(false)
                        {
                            timeout_guard.restore();
                        }
                        send_notice_and_snapshot(&event_tx, "热点已关闭", result);
                    }
                    HotspotCommand::Apply(config) => {
                        let result = apply_running_configuration(&config);
                        if result.is_err()
                            && !snapshot_inner()
                                .map(|snapshot| snapshot.running)
                                .unwrap_or(false)
                        {
                            timeout_guard.restore();
                        }
                        send_notice_and_snapshot(&event_tx, "热点配置已应用", result);
                    }
                    HotspotCommand::Shutdown => {
                        let _ = stop_current();
                        timeout_guard.restore();
                        break;
                    }
                }
            }
        })
        .expect("failed to create WinRT hotspot worker");
    command_tx
}

#[derive(Default)]
struct WindowsTimeoutGuard {
    disabled_by_app: bool,
}

impl WindowsTimeoutGuard {
    fn is_suppressed(&self) -> bool {
        self.disabled_by_app
    }

    /// 热点运行期间关闭 Windows 的无连接自动关闭计时器，改由应用统一控制。
    fn suppress(&mut self) -> Result<()> {
        if self.disabled_by_app {
            return Ok(());
        }
        if !NetworkOperatorTetheringManager::IsNoConnectionsTimeoutEnabled()
            .context("无法查询 Windows 无连接自动关闭设置")?
        {
            return Ok(());
        }
        match NetworkOperatorTetheringManager::DisableNoConnectionsTimeoutAsync() {
            Ok(operation) => {
                wait_action(operation).context("无法暂时关闭 Windows 无连接自动关闭计时器")?;
            }
            Err(_) => {
                NetworkOperatorTetheringManager::DisableNoConnectionsTimeout()
                    .context("无法暂时关闭 Windows 无连接自动关闭计时器")?;
            }
        }
        self.disabled_by_app = true;
        Ok(())
    }

    /// 仅在应用确实修改过系统计时器时恢复 Windows 原设置。
    fn restore(&mut self) {
        if !self.disabled_by_app {
            return;
        }
        let restored = NetworkOperatorTetheringManager::EnableNoConnectionsTimeoutAsync()
            .ok()
            .is_some_and(|operation| wait_action(operation).is_ok());
        if !restored {
            let _ = NetworkOperatorTetheringManager::EnableNoConnectionsTimeout();
        }
        self.disabled_by_app = false;
    }
}

fn timeout_guard_warning(error: anyhow::Error) -> HotspotEvent {
    HotspotEvent::Notice(OperationNotice {
        title: "Windows 无连接自动关闭仍处于启用状态".into(),
        error: Some(format!("{error:#}")),
    })
}

/// 临时关闭并恢复 Windows 无连接计时器，供命令行诊断验证系统接口可用。
pub fn verify_timeout_control() -> Result<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let before = NetworkOperatorTetheringManager::IsNoConnectionsTimeoutEnabled()
        .context("无法查询 Windows 无连接自动关闭设置")?;
    let mut guard = WindowsTimeoutGuard::default();
    guard.suppress()?;
    let during = NetworkOperatorTetheringManager::IsNoConnectionsTimeoutEnabled()
        .context("无法确认 Windows 无连接自动关闭状态")?;
    guard.restore();
    let after = NetworkOperatorTetheringManager::IsNoConnectionsTimeoutEnabled()
        .context("无法确认 Windows 无连接自动关闭设置是否恢复")?;
    if during {
        return Err(anyhow!("Windows 无连接自动关闭计时器未能暂时关闭"));
    }
    if !before && after {
        return Err(anyhow!("诊断后错误地修改了 Windows 原有的关闭设置"));
    }
    Ok(format!(
        "before_enabled={before} during_enabled={during} after_enabled={after}"
    ))
}

fn send_notice_and_snapshot(event_tx: &Sender<HotspotEvent>, title: &str, result: Result<()>) {
    let notice = match result {
        Ok(()) => OperationNotice {
            title: title.into(),
            error: None,
        },
        Err(error) => OperationNotice {
            title: title.into(),
            error: Some(format!("{error:#}")),
        },
    };
    let _ = event_tx.send(HotspotEvent::Notice(notice));
    let _ = event_tx.send(HotspotEvent::Snapshot(collect_snapshot()));
}

fn start_hotspot(config: &HotspotConfig) -> Result<()> {
    config.validate().map_err(anyhow::Error::msg)?;
    let (profile, manager) = manager()?;
    if manager.TetheringOperationalState()? == TetheringOperationalState::On {
        configure_manager(&manager, config, &profile)?;
        return Ok(());
    }
    configure_manager(&manager, config, &profile)?;
    let result = wait_operation(manager.StartTetheringAsync()?)
        .context("Windows 没有完成启动移动热点操作")?;
    check_tether_result(&result, true)
}

fn stop_current() -> Result<()> {
    let (_, manager) = manager()?;
    let state = manager.TetheringOperationalState()?;
    if state == TetheringOperationalState::Off || state == TetheringOperationalState::Unknown {
        return Ok(());
    }
    let result = wait_operation(manager.StopTetheringAsync()?)
        .context("Windows 没有完成关闭移动热点操作")?;
    check_tether_result(&result, false)
}

fn apply_running_configuration(config: &HotspotConfig) -> Result<()> {
    config.validate().map_err(anyhow::Error::msg)?;
    let (profile, manager) = manager()?;
    let was_running = manager.TetheringOperationalState()? == TetheringOperationalState::On;
    if was_running {
        let result = wait_operation(manager.StopTetheringAsync()?).context("重启热点前关闭失败")?;
        check_tether_result(&result, false)?;
    }
    configure_manager(&manager, config, &profile)?;
    if was_running {
        let result =
            wait_operation(manager.StartTetheringAsync()?).context("应用配置后重新启动热点失败")?;
        check_tether_result(&result, true)?;
    }
    Ok(())
}

fn configure_manager(
    manager: &NetworkOperatorTetheringManager,
    config: &HotspotConfig,
    _profile: &ConnectionProfile,
) -> Result<()> {
    let current = manager.GetCurrentAccessPointConfiguration()?;
    current.SetSsid(&HSTRING::from(config.ssid.trim()))?;
    current.SetPassphrase(&HSTRING::from(config.passphrase.as_str()))?;
    apply_band(&current, config.band)?;
    wait_action(manager.ConfigureAccessPointAsync(&current)?)
}

fn apply_band(
    current: &NetworkOperatorTetheringAccessPointConfiguration,
    preference: BandPreference,
) -> Result<()> {
    let band = match preference {
        BandPreference::Auto => return Ok(()),
        BandPreference::Prefer24 => TetheringWiFiBand::TwoPointFourGigahertz,
        BandPreference::Prefer5 => TetheringWiFiBand::FiveGigahertz,
    };
    let supported = current.IsBandSupported(band).unwrap_or(false);
    if !supported {
        return Err(anyhow!(
            "当前无线网卡或 Windows 版本不支持所选的 {} 频段",
            preference.label()
        ));
    }
    current
        .SetBand(band)
        .with_context(|| format!("无法设置 {} 频段", preference.label()))
}

fn manager() -> Result<(ConnectionProfile, NetworkOperatorTetheringManager)> {
    let profile = preferred_connection_profile()
        .context("没有找到可共享的已连接网络，请先让电脑连接互联网或有线局域网")?;
    let capability =
        NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&profile)
            .context("无法查询 Windows 移动热点能力")?;
    if capability != TetheringCapability::Enabled {
        return Err(anyhow!(capability_message(capability)));
    }
    let manager = NetworkOperatorTetheringManager::CreateFromConnectionProfile(&profile)
        .context("无法创建 Windows 移动热点管理器")?;
    Ok((profile, manager))
}

fn preferred_connection_profile() -> Result<ConnectionProfile> {
    if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() {
        return Ok(profile);
    }
    let profiles = NetworkInformation::GetConnectionProfiles()?;
    let mut best: Option<(u8, ConnectionProfile)> = None;
    for index in 0..profiles.Size()? {
        let profile = profiles.GetAt(index)?;
        let rank = match profile
            .GetNetworkConnectivityLevel()
            .unwrap_or(NetworkConnectivityLevel::None)
        {
            NetworkConnectivityLevel::InternetAccess => 4,
            NetworkConnectivityLevel::ConstrainedInternetAccess => 3,
            NetworkConnectivityLevel::LocalAccess => 2,
            NetworkConnectivityLevel::None => 0,
            _ => 0,
        };
        if rank > 0 && best.as_ref().map(|item| rank > item.0).unwrap_or(true) {
            best = Some((rank, profile));
        }
    }
    best.map(|item| item.1)
        .ok_or_else(|| anyhow!("当前没有可共享的网络连接"))
}

fn collect_snapshot() -> HotspotSnapshot {
    match snapshot_inner() {
        Ok(snapshot) => snapshot,
        Err(error) => HotspotSnapshot {
            notice: Some(format!("{error:#}")),
            ..Default::default()
        },
    }
}

fn snapshot_inner() -> Result<HotspotSnapshot> {
    let (profile, manager) = manager()?;
    let state = manager.TetheringOperationalState()?;
    let configuration = manager.GetCurrentAccessPointConfiguration()?;
    let connectivity = profile.GetNetworkConnectivityLevel()?;
    let mut snapshot = HotspotSnapshot {
        running: state == TetheringOperationalState::On,
        transitional: state == TetheringOperationalState::InTransition,
        ssid: configuration
            .Ssid()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default(),
        max_clients: manager.MaxClientCount().unwrap_or(0),
        upstream_name: profile
            .ProfileName()
            .map(|value| value.to_string_lossy())
            .unwrap_or_else(|_| "当前网络".into()),
        internet_access: connectivity == NetworkConnectivityLevel::InternetAccess,
        wide_area_network: profile.IsWlanConnectionProfile().unwrap_or(false),
        band_supported_24: configuration
            .IsBandSupported(TetheringWiFiBand::TwoPointFourGigahertz)
            .unwrap_or(false),
        band_supported_5: configuration
            .IsBandSupported(TetheringWiFiBand::FiveGigahertz)
            .unwrap_or(false),
        ..Default::default()
    };
    snapshot.client_count = manager.ClientCount().unwrap_or(0);
    if let Ok(clients) = manager.GetTetheringClients() {
        for index in 0..clients.Size().unwrap_or(0) {
            let Ok(client) = clients.GetAt(index) else {
                continue;
            };
            let mac = client
                .MacAddress()
                .map(|value| normalize_mac(&value.to_string_lossy()))
                .unwrap_or_else(|_| "未知 MAC".into());
            let (ip, host_name) = client_host_details(&client);
            snapshot.clients.push(HotspotClient { mac, ip, host_name });
        }
    }
    Ok(snapshot)
}

fn client_host_details(
    client: &windows::Networking::NetworkOperators::NetworkOperatorTetheringClient,
) -> (Option<String>, Option<String>) {
    let Ok(host_names) = client.HostNames() else {
        return (None, None);
    };
    let mut ip = None;
    let mut name = None;
    for index in 0..host_names.Size().unwrap_or(0) {
        let Ok(host) = host_names.GetAt(index) else {
            continue;
        };
        let Ok(value) = host.DisplayName() else {
            continue;
        };
        let value = value.to_string_lossy();
        if host.Type().ok() == Some(HostNameType::Ipv4) && ip.is_none() {
            ip = Some(value.clone());
        }
        if !value.is_empty() && host.Type().ok() != Some(HostNameType::Ipv4) && name.is_none() {
            name = Some(value);
        }
    }
    (ip, name)
}

fn normalize_mac(mac: &str) -> String {
    mac.trim()
        .replace('-', ":")
        .chars()
        .flat_map(|character| character.to_uppercase())
        .collect()
}

fn capability_message(capability: TetheringCapability) -> &'static str {
    if capability == TetheringCapability::DisabledByGroupPolicy {
        "系统策略禁用了移动热点，请联系设备管理员"
    } else if capability == TetheringCapability::DisabledByHardwareLimitation {
        "无线网卡不支持 Windows 移动热点"
    } else if capability == TetheringCapability::DisabledByOperator {
        "当前网络运营商禁止共享此连接"
    } else if capability == TetheringCapability::DisabledBySku {
        "当前 Windows 版本不提供移动热点"
    } else {
        "Windows 移动热点当前不可用，请检查无线网卡驱动和网络连接"
    }
}

fn check_tether_result(
    result: &windows::Networking::NetworkOperators::NetworkOperatorTetheringOperationResult,
    starting: bool,
) -> Result<()> {
    let status = result.Status()?;
    if status == TetheringOperationStatus::Success
        || (starting && status == TetheringOperationStatus::AlreadyOn)
    {
        return Ok(());
    }
    let detail = result
        .AdditionalErrorMessage()
        .map(|value| value.to_string_lossy())
        .unwrap_or_default();
    let reason = if status == TetheringOperationStatus::WiFiDeviceOff {
        "无线网卡已关闭，请先在 Windows 中打开 WLAN"
    } else if status == TetheringOperationStatus::RadioRestriction {
        "无线广播受到系统策略或飞行模式限制"
    } else if status == TetheringOperationStatus::OperationInProgress {
        "另一个热点操作正在进行，请稍后重试"
    } else if status == TetheringOperationStatus::NetworkLimitedConnectivity {
        "上游网络当前没有可用互联网连接"
    } else {
        "Windows 未能完成移动热点操作"
    };
    if detail.trim().is_empty() {
        Err(anyhow!(reason))
    } else {
        Err(anyhow!("{reason}：{detail}"))
    }
}

fn wait_action(operation: IAsyncAction) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(35);
    loop {
        match operation.Status()? {
            windows_future::AsyncStatus::Completed => {
                return operation.GetResults().map_err(Into::into);
            }
            windows_future::AsyncStatus::Canceled => {
                return Err(anyhow!("Windows 取消了热点配置操作"));
            }
            windows_future::AsyncStatus::Error => {
                return Err(anyhow!("Windows 热点配置操作返回错误"));
            }
            windows_future::AsyncStatus::Started => {
                if Instant::now() >= deadline {
                    return Err(anyhow!("等待 Windows 完成热点配置超时"));
                }
                thread::sleep(Duration::from_millis(25));
            }
            _ => return Err(anyhow!("Windows 返回了未知的热点操作状态")),
        }
    }
}

fn wait_operation<T: RuntimeType + 'static>(operation: IAsyncOperation<T>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(35);
    loop {
        match operation.Status()? {
            windows_future::AsyncStatus::Completed => {
                return operation.GetResults().map_err(Into::into);
            }
            windows_future::AsyncStatus::Canceled => {
                return Err(anyhow!("Windows 取消了热点操作"));
            }
            windows_future::AsyncStatus::Error => {
                return Err(anyhow!("Windows 热点操作返回错误"));
            }
            windows_future::AsyncStatus::Started => {
                if Instant::now() >= deadline {
                    return Err(anyhow!("等待 Windows 完成热点操作超时"));
                }
                thread::sleep(Duration::from_millis(25));
            }
            _ => return Err(anyhow!("Windows 返回了未知的热点操作状态")),
        }
    }
}
