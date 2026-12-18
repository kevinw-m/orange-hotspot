use anyhow::{anyhow, Context, Result};
use std::ffi::{OsStr, OsString};
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use uuid::Uuid;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_CANCELLED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HELPER_TIMEOUT_MS: u32 = 180_000;

#[derive(Clone, Debug)]
pub enum GuardAction {
    AllowShare { port: u16, program: PathBuf },
    RemoveShare,
    SetBlock { ip: String, blocked: bool },
    SetLimit { ip: String, kbps: u64 },
}

impl GuardAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::AllowShare { .. } => "放行局域网文件互传",
            Self::RemoveShare => "撤销文件互传防火墙规则",
            Self::SetBlock { blocked: true, .. } => "禁止设备联网",
            Self::SetBlock { blocked: false, .. } => "解除设备禁止",
            Self::SetLimit { kbps: 0, .. } => "取消设备限速",
            Self::SetLimit { .. } => "设置设备限速",
        }
    }
}

#[derive(Debug)]
pub struct GuardNotice {
    pub action: GuardAction,
    pub result: Result<(), String>,
}

/// 串行执行需要 UAC 的系统策略操作，防止多个提权窗口争用同一规则。
pub fn spawn_guard_worker(notice_tx: Sender<GuardNotice>) -> Sender<GuardAction> {
    let (action_tx, action_rx) = std::sync::mpsc::channel::<GuardAction>();
    std::thread::Builder::new()
        .name("hotspot-guard".into())
        .spawn(move || {
            while let Ok(action) = action_rx.recv() {
                let result = run_elevated(&action).map_err(|error| format!("{error:#}"));
                let _ = notice_tx.send(GuardNotice { action, result });
            }
        })
        .expect("failed to create guard worker");
    action_tx
}

fn run_elevated(action: &GuardAction) -> Result<()> {
    validate_action(action)?;
    let executable = std::env::current_exe().context("无法定位程序自身路径")?;
    let result_path =
        std::env::temp_dir().join(format!("orange-hotspot-guard-{}.txt", Uuid::new_v4()));
    let arguments = elevated_arguments(action, &result_path);
    let parameters = arguments
        .iter()
        .map(|argument| quote_windows_arg(argument))
        .collect::<Vec<_>>()
        .join(" ");
    let launch_result = shell_execute_runas(&executable, &parameters);
    let status = launch_result.and_then(|code| {
        let detail = std::fs::read_to_string(&result_path).unwrap_or_default();
        let _ = std::fs::remove_file(&result_path);
        if code == 0 {
            Ok(())
        } else if detail.trim().is_empty() {
            Err(anyhow!("系统策略助手退出，错误码 {code}"))
        } else {
            Err(anyhow!("{}", detail.trim()))
        }
    });
    let _ = std::fs::remove_file(&result_path);
    status
}

fn validate_action(action: &GuardAction) -> Result<()> {
    match action {
        GuardAction::AllowShare { port, program } => {
            if *port < 1024 {
                return Err(anyhow!("文件互传端口无效"));
            }
            if !program.is_file() {
                return Err(anyhow!("文件互传程序路径不存在"));
            }
        }
        GuardAction::RemoveShare => {}
        GuardAction::SetBlock { ip, .. } | GuardAction::SetLimit { ip, .. } => {
            let address: Ipv4Addr = ip.parse().context("设备 IPv4 地址无效")?;
            if !(address.is_private() || address.is_link_local()) {
                return Err(anyhow!("只允许为热点局域网内的私有 IPv4 地址设置策略"));
            }
        }
    }
    if let GuardAction::SetLimit { kbps, .. } = action {
        if *kbps != 0 && !(64..=1_000_000).contains(kbps) {
            return Err(anyhow!("限速值超出支持范围"));
        }
    }
    Ok(())
}

fn elevated_arguments(action: &GuardAction, result_path: &Path) -> Vec<OsString> {
    let mut arguments = vec![OsString::from("--elevated")];
    match action {
        GuardAction::AllowShare { port, program } => {
            arguments.extend([
                OsString::from("allow-share"),
                OsString::from(port.to_string()),
                program.as_os_str().to_owned(),
            ]);
        }
        GuardAction::RemoveShare => arguments.push(OsString::from("remove-share")),
        GuardAction::SetBlock { ip, blocked } => {
            arguments.extend([
                OsString::from(if *blocked { "block" } else { "unblock" }),
                OsString::from(ip),
            ]);
        }
        GuardAction::SetLimit { ip, kbps } => {
            arguments.extend([
                OsString::from("limit"),
                OsString::from(ip),
                OsString::from(kbps.to_string()),
            ]);
        }
    }
    arguments.push(OsString::from("--result"));
    arguments.push(result_path.as_os_str().to_owned());
    arguments
}

/// 入口检测：提权后的同一程序只运行系统策略助手，不创建桌面窗口。
pub fn try_run_helper() -> Option<i32> {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().as_deref() != Some(OsStr::new("--elevated")) {
        return None;
    }
    let remaining: Vec<OsString> = arguments.collect();
    let Some(result_position) = remaining
        .iter()
        .position(|argument| argument == OsStr::new("--result"))
    else {
        return Some(2);
    };
    let result_path = remaining
        .get(result_position + 1)
        .cloned()
        .unwrap_or_default();
    let command = &remaining[..result_position];
    let result = execute_helper_command(command);
    let succeeded = result.is_ok();
    let message = match result {
        Ok(()) => "OK".to_owned(),
        Err(error) => error,
    };
    let _ = std::fs::write(result_path, message);
    Some(if succeeded { 0 } else { 1 })
}

fn execute_helper_command(arguments: &[OsString]) -> std::result::Result<(), String> {
    let Some(action) = arguments.first().and_then(|value| value.to_str()) else {
        return Err("系统策略助手缺少操作参数".into());
    };
    let script = match action {
        "allow-share" => {
            let port: u16 = arguments
                .get(1)
                .and_then(|value| value.to_str())
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| "文件互传端口无效".to_owned())?;
            let program = arguments
                .get(2)
                .map(PathBuf::from)
                .ok_or_else(|| "文件互传程序路径缺失".to_owned())?;
            if port < 1024 || !program.is_file() {
                return Err("文件互传放行参数无效".into());
            }
            allow_share_script(port, &program)
        }
        "remove-share" => remove_share_script(),
        "block" | "unblock" => {
            let ip = validated_helper_ip(arguments.get(1))?;
            block_script(&ip, action == "block")
        }
        "limit" => {
            let ip = validated_helper_ip(arguments.get(1))?;
            let kbps: u64 = arguments
                .get(2)
                .and_then(|value| value.to_str())
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| "设备限速值无效".to_owned())?;
            if kbps != 0 && !(64..=1_000_000).contains(&kbps) {
                return Err("设备限速值超出范围".into());
            }
            limit_script(&ip, kbps)
        }
        _ => return Err("未知的系统策略操作".into()),
    };
    run_powershell(&script)
}

fn validated_helper_ip(value: Option<&OsString>) -> std::result::Result<Ipv4Addr, String> {
    let address: Ipv4Addr = value
        .and_then(|value| value.to_str())
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| "设备 IPv4 地址无效".to_owned())?;
    if !(address.is_private() || address.is_link_local()) {
        return Err("只允许为私有 IPv4 地址设置策略".into());
    }
    Ok(address)
}

const POWERSHELL_PRELUDE: &str = r#"
$ProgressPreference = 'SilentlyContinue'
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try {
    Import-Module NetSecurity,NetQos -ErrorAction Stop
    function Remove-OrangeFirewall {
        param([string]$Name)
        try {
            Remove-NetFirewallRule -Name $Name -PolicyStore ActiveStore -Confirm:$false -ErrorAction Stop | Out-Null
        } catch {
            if ($_.FullyQualifiedErrorId -notlike '*NotFound*') { throw }
        }
    }
    function Remove-OrangeQos {
        param([string]$Name)
        try {
            Remove-NetQosPolicy -Name $Name -PolicyStore ActiveStore -Confirm:$false -ErrorAction Stop | Out-Null
        } catch {
            if ($_.FullyQualifiedErrorId -notlike '*NotFound*') { throw }
        }
    }
"#;

const POWERSHELL_EPILOGUE: &str = r#"
    exit 0
} catch {
    $message = ($_ | Out-String -Width 300).Trim()
    if ([string]::IsNullOrWhiteSpace($message)) { $message = $_.Exception.Message }
    try { [Console]::Error.WriteLine($message) } catch {}
    exit 1
}
"#;

fn powershell_script(body: &str) -> String {
    format!("{POWERSHELL_PRELUDE}{body}{POWERSHELL_EPILOGUE}")
}

fn run_powershell(body: &str) -> std::result::Result<(), String> {
    let script = powershell_script(body);
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-OutputFormat",
            "Text",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("无法启动 Windows 系统策略模块：{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let detail = if !stderr.is_empty() { stderr } else { stdout };
    Err(if detail.is_empty() {
        format!("Windows 策略命令失败，退出码 {:?}", output.status.code())
    } else {
        detail
    })
}

fn ip_tag(ip: Ipv4Addr) -> String {
    ip.to_string().replace('.', "_")
}

fn allow_share_script(port: u16, program: &Path) -> String {
    let program = ps_quote(&program.to_string_lossy());
    format!(
        "Remove-OrangeFirewall 'OrangeHotspot File Share'; \
         New-NetFirewallRule -Name 'OrangeHotspot File Share' -DisplayName '热橙文件互传' \
         -PolicyStore ActiveStore -Direction Inbound -Action Allow -Profile Any -Protocol TCP \
         -LocalPort {port} -Program {program} -Enabled True -ErrorAction Stop | Out-Null;"
    )
}

fn remove_share_script() -> String {
    "Remove-OrangeFirewall 'OrangeHotspot File Share';".into()
}

fn block_script(ip: &Ipv4Addr, blocked: bool) -> String {
    let tag = ip_tag(*ip);
    let address = ip.to_string();
    let mut script = format!(
        "Remove-OrangeFirewall 'OrangeHotspot Block {tag} Out'; \
         Remove-OrangeFirewall 'OrangeHotspot Block {tag} In';"
    );
    if blocked {
        script.push_str(&format!(
            " New-NetFirewallRule -Name 'OrangeHotspot Block {tag} Out' -DisplayName '热橙禁止设备联网（出站）' \
             -PolicyStore ActiveStore -Direction Outbound -Action Block -RemoteAddress '{address}' -Profile Any -Enabled True -ErrorAction Stop | Out-Null; \
             New-NetFirewallRule -Name 'OrangeHotspot Block {tag} In' -DisplayName '热橙禁止设备联网（入站）' \
             -PolicyStore ActiveStore -Direction Inbound -Action Block -RemoteAddress '{address}' -Profile Any -Enabled True -ErrorAction Stop | Out-Null;"
        ));
    }
    script
}

fn limit_script(ip: &Ipv4Addr, kbps: u64) -> String {
    let tag = ip_tag(*ip);
    let address = ip.to_string();
    let bits = kbps.saturating_mul(1024);
    let mut script = format!(
        "Remove-OrangeQos 'OrangeHotspot {tag} Down'; \
         Remove-OrangeQos 'OrangeHotspot {tag} Up';"
    );
    if kbps != 0 {
        script.push_str(&format!(
            " New-NetQosPolicy -Name 'OrangeHotspot {tag} Down' -PolicyStore ActiveStore \
         -IPDstPrefixMatchCondition '{address}/32' -ThrottleRateActionBitsPerSecond ([uint64]{bits}) -ErrorAction Stop | Out-Null; \
         New-NetQosPolicy -Name 'OrangeHotspot {tag} Up' -PolicyStore ActiveStore \
         -IPSrcPrefixMatchCondition '{address}/32' -ThrottleRateActionBitsPerSecond ([uint64]{bits}) -ErrorAction Stop | Out-Null;"
        ));
    }
    script
}

fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn quote_windows_arg(value: &OsStr) -> String {
    let value = value.to_string_lossy();
    if !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_./:\\".contains(character))
    {
        return value.into_owned();
    }
    let mut result = String::from("\"");
    let mut backslashes = 0usize;
    for character in value.chars() {
        if character == '\\' {
            backslashes += 1;
        } else if character == '"' {
            result.push_str(&"\\".repeat(backslashes * 2 + 1));
            result.push('"');
            backslashes = 0;
        } else {
            if backslashes > 0 {
                result.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
            }
            result.push(character);
        }
    }
    result.push_str(&"\\".repeat(backslashes * 2));
    result.push('"');
    result
}

fn shell_execute_runas(executable: &Path, parameters: &str) -> Result<i32> {
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = parameters
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Err(error) = ShellExecuteExW(&mut info) {
            let last = GetLastError();
            if last == ERROR_CANCELLED || error.code().0 as u32 == ERROR_CANCELLED.0 {
                return Err(anyhow!("已取消管理员授权，系统策略未修改"));
            }
            return Err(anyhow!("无法启动管理员授权窗口：{error}"));
        }
        if info.hProcess.is_invalid() {
            return Err(anyhow!("管理员授权窗口未返回进程句柄"));
        }
        let wait = WaitForSingleObject(info.hProcess, HELPER_TIMEOUT_MS);
        if wait == WAIT_TIMEOUT {
            let _ = CloseHandle(info.hProcess);
            return Err(anyhow!("等待系统策略操作超时"));
        }
        let mut exit_code = 1u32;
        let read_result = GetExitCodeProcess(info.hProcess, &mut exit_code);
        let _ = CloseHandle(info.hProcess);
        if wait != WAIT_OBJECT_0 {
            return Err(anyhow!("等待系统策略操作失败"));
        }
        read_result.context("无法读取系统策略操作结果")?;
        Ok(exit_code as i32)
    }
}

use std::os::windows::ffi::OsStrExt;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_scripts_contain_only_validated_values() {
        let ip = Ipv4Addr::new(192, 168, 137, 24);
        let script = limit_script(&ip, 512);
        assert!(script.contains("'192.168.137.24/32'"));
        assert!(script.contains("524288"));
        assert!(!script.contains("; rm"));
        let block = block_script(&ip, true);
        assert!(block.contains("OrangeHotspot Block 192_168_137_24 Out"));
        assert!(block.contains("-Direction Outbound -Action Block"));
    }

    #[test]
    fn missing_policy_is_ignored_and_success_exits_zero() {
        let script = powershell_script(&limit_script(&Ipv4Addr::new(192, 168, 137, 24), 0));
        assert!(script.contains("Remove-OrangeQos 'OrangeHotspot 192_168_137_24 Down'"));
        assert!(script.contains("Remove-OrangeQos 'OrangeHotspot 192_168_137_24 Up'"));
        assert!(script.contains("FullyQualifiedErrorId -notlike '*NotFound*'"));
        assert!(script.contains("exit 0"));
        assert!(script.contains("exit 1"));
        assert!(!script.contains("SilentlyContinue;"));
    }

    #[test]
    fn public_addresses_are_not_accepted_as_hotspot_clients() {
        let action = GuardAction::SetBlock {
            ip: "8.8.8.8".into(),
            blocked: true,
        };
        assert!(validate_action(&action).is_err());
    }

    #[test]
    fn windows_arguments_are_quoted_for_spaces() {
        assert_eq!(quote_windows_arg(OsStr::new("abc")), "abc");
        assert_eq!(
            quote_windows_arg(OsStr::new(r"C:\Program Files\Orange Hotspot.exe")),
            "\"C:\\Program Files\\Orange Hotspot.exe\""
        );
    }
}
