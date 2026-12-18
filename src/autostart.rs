use anyhow::{anyhow, Result};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "OrangeHotspot";

/// 为当前 Windows 用户启用或取消登录后自动启动，不修改其他用户或系统级启动项。
pub fn set_enabled(enabled: bool, executable: &Path) -> Result<()> {
    let mut key = HKEY::default();
    let key_path = wide_null(RUN_KEY);
    let open = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if open != ERROR_SUCCESS {
        return Err(registry_error("打开启动项注册表", open.0));
    }

    let value_name = wide_null(VALUE_NAME);
    let result = if enabled {
        let command = format!("\"{}\"", executable.to_string_lossy());
        let command = wide_null(command.as_str());
        let bytes =
            unsafe { std::slice::from_raw_parts(command.as_ptr().cast::<u8>(), command.len() * 2) };
        let code = unsafe {
            RegSetValueExW(
                key,
                PCWSTR(value_name.as_ptr()),
                Some(0),
                REG_SZ,
                Some(bytes),
            )
        };
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(registry_error("写入开机启动项", code.0))
        }
    } else {
        let code = unsafe { RegDeleteValueW(key, PCWSTR(value_name.as_ptr())) };
        if code == ERROR_SUCCESS || code == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(registry_error("删除开机启动项", code.0))
        }
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

fn wide_null(value: &str) -> Vec<u16> {
    OsStr::new(value).encode_wide().chain(Some(0)).collect()
}

fn registry_error(action: &str, code: u32) -> anyhow::Error {
    anyhow!("{action}失败（Windows 错误码 {code}）")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_value_contains_a_quoted_executable_path() {
        let path = Path::new(r"C:\Program Files\Orange Hotspot\orange-hotspot.exe");
        assert_eq!(
            format!("\"{}\"", path.to_string_lossy()),
            "\"C:\\Program Files\\Orange Hotspot\\orange-hotspot.exe\""
        );
    }
}
