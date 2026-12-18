use anyhow::{anyhow, Result};
use std::ffi::OsStr;
use std::net::Ipv4Addr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_FRIENDLY_NAME, GAA_FLAG_SKIP_MULTICAST, GET_ADAPTERS_ADDRESSES_FLAGS,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::Networking::WinSock::{NldsPreferred, AF_INET, SOCKADDR_IN};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[cfg(debug_assertions)]
const SINGLE_INSTANCE_MUTEX: &str =
    r"Local\HotOrange.SingleInstance.Debug.D9AE9EF0-B373-4B4D-9615-B760A7F99534";
#[cfg(not(debug_assertions))]
const SINGLE_INSTANCE_MUTEX: &str =
    r"Local\HotOrange.SingleInstance.D9AE9EF0-B373-4B4D-9615-B760A7F99534";
#[cfg(debug_assertions)]
const SINGLE_INSTANCE_ACTIVATION_EVENT: &str =
    r"Local\HotOrange.Activate.Debug.D9AE9EF0-B373-4B4D-9615-B760A7F99534";
#[cfg(not(debug_assertions))]
const SINGLE_INSTANCE_ACTIVATION_EVENT: &str =
    r"Local\HotOrange.Activate.D9AE9EF0-B373-4B4D-9615-B760A7F99534";

/// 持有当前 Windows 会话的单实例互斥量；离开作用域时由系统自动释放。
pub struct SingleInstanceGuard {
    handle: HANDLE,
    activation_event: HANDLE,
    activation_pending: Arc<AtomicBool>,
    watcher_stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.watcher_stop.store(true, Ordering::Release);
        if let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
        unsafe {
            let _ = CloseHandle(self.activation_event);
            let _ = CloseHandle(self.handle);
        }
    }
}

impl SingleInstanceGuard {
    /// 监听其他进程发出的激活事件，并主动唤醒窗口隐藏后休眠的 egui 事件循环。
    pub fn wake_on_activation(&mut self, context: eframe::egui::Context) {
        if self.watcher.is_some() {
            return;
        }
        let activation_event = self.activation_event.0 as usize;
        let activation_pending = Arc::clone(&self.activation_pending);
        let watcher_stop = Arc::clone(&self.watcher_stop);
        self.watcher = Some(thread::spawn(move || {
            while !watcher_stop.load(Ordering::Acquire) {
                let activation_event = HANDLE(activation_event as *mut std::ffi::c_void);
                if unsafe { WaitForSingleObject(activation_event, 100) } == WAIT_OBJECT_0 {
                    activation_pending.store(true, Ordering::Release);
                    context.request_repaint();
                }
            }
        }));
    }

    /// 消耗原实例收到的激活通知；多次快捷方式启动会合并为一次恢复请求。
    pub fn take_activation_request(&self) -> bool {
        self.activation_pending.swap(false, Ordering::AcqRel)
    }
}

/// 尝试取得单实例锁；`None` 表示当前用户会话中已经有热橙实例。
pub fn acquire_single_instance() -> Result<Option<SingleInstanceGuard>> {
    let name = wide(SINGLE_INSTANCE_MUTEX);
    let handle = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) }
        .map_err(|error| anyhow!("无法创建热橙单实例锁：{error}"))?;
    let already_exists =
        unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return Ok(None);
    }
    let activation_name = wide(SINGLE_INSTANCE_ACTIVATION_EVENT);
    let activation_event =
        unsafe { CreateEventW(None, false, false, PCWSTR(activation_name.as_ptr())) };
    match activation_event {
        Ok(activation_event) => Ok(Some(SingleInstanceGuard {
            handle,
            activation_event,
            activation_pending: Arc::new(AtomicBool::new(false)),
            watcher_stop: Arc::new(AtomicBool::new(false)),
            watcher: None,
        })),
        Err(error) => {
            unsafe {
                let _ = CloseHandle(handle);
            }
            Err(anyhow!("无法创建热橙实例激活事件：{error}"))
        }
    }
}

/// 通知原实例恢复并置前主窗口，避免跨进程直接改窗口状态破坏 eframe 的可见性记录。
pub fn activate_existing_instance(timeout: Duration) -> bool {
    let event_name = wide(SINGLE_INSTANCE_ACTIVATION_EVENT);
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(event) =
            unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(event_name.as_ptr())) }
        {
            let signaled = unsafe { SetEvent(event).is_ok() };
            unsafe {
                let _ = CloseHandle(event);
            }
            if signaled {
                return true;
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(125));
    }
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value).encode_wide().chain(Some(0)).collect()
}

/// 读取当前处于启用状态的 Wi-Fi Direct 虚拟适配器 IPv4 地址。
pub fn hotspot_ipv4() -> Option<String> {
    let flags = GET_ADAPTERS_ADDRESSES_FLAGS(
        GAA_FLAG_SKIP_ANYCAST.0
            | GAA_FLAG_SKIP_MULTICAST.0
            | GAA_FLAG_SKIP_DNS_SERVER.0
            | GAA_FLAG_SKIP_FRIENDLY_NAME.0,
    );
    let mut size = 24 * 1024u32;
    for _ in 0..4 {
        let capacity = (size as usize).div_ceil(8);
        let mut storage = vec![0u64; capacity];
        let result = unsafe {
            GetAdaptersAddresses(
                AF_INET.0 as u32,
                flags,
                None,
                Some(storage.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
                &mut size,
            )
        };
        if result == ERROR_BUFFER_OVERFLOW.0 {
            size = size.saturating_add(4096);
            continue;
        }
        if result != ERROR_SUCCESS.0 {
            return None;
        }

        let mut best: Option<(u8, Ipv4Addr)> = None;
        let mut adapter = storage.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while let Some(current) = unsafe { adapter.as_ref() } {
            let description = unsafe { current.Description.to_string() }.unwrap_or_default();
            let lower = description.to_ascii_lowercase();
            if lower.contains("wi-fi direct virtual adapter")
                || lower.contains("hosted network virtual adapter")
            {
                let mut unicast = current.FirstUnicastAddress;
                while let Some(address) = unsafe { unicast.as_ref() } {
                    let sockaddr = address.Address.lpSockaddr;
                    if !sockaddr.is_null() && address.Address.iSockaddrLength >= 8 {
                        let ipv4 = unsafe { &*(sockaddr.cast::<SOCKADDR_IN>()) };
                        if ipv4.sin_family == AF_INET {
                            let octets = unsafe { ipv4.sin_addr.S_un.S_addr }.to_ne_bytes();
                            let ip = Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3]);
                            if ip.is_private() && !ip.is_link_local() {
                                let score = if address.DadState == NldsPreferred {
                                    2
                                } else {
                                    1
                                };
                                if best.as_ref().is_none_or(|current| score > current.0) {
                                    best = Some((score, ip));
                                }
                            }
                        }
                    }
                    unicast = address.Next;
                }
            }
            adapter = current.Next;
        }
        return best.map(|(_, ip)| ip.to_string());
    }
    None
}

/// 使用 Windows 默认浏览器打开发布在指定仓库下的 HTTPS 页面。
pub fn open_repository_url(url: &str) -> Result<()> {
    if !url.starts_with("https://github.com/kevinw-m/orange-hotspot") {
        return Err(anyhow!("只允许打开热橙 GitHub 仓库页面"));
    }
    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(anyhow!("Windows 无法打开默认浏览器"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_launcher_rejects_unrelated_origins() {
        assert!(open_repository_url("https://example.com").is_err());
        assert!(open_repository_url("file:///C:/Windows/System32/cmd.exe").is_err());
    }
}
