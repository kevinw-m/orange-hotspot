use crate::model::{DeviceBook, Settings};
use anyhow::{Context, Result};
use rand::{distributions::Alphanumeric, Rng};
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

pub struct Store {
    root: PathBuf,
}

impl Store {
    /// 打开应用数据目录；目录不可创建时保留内存配置并返回可读错误。
    pub fn open() -> Result<Self> {
        let root = dirs::data_dir()
            .context("无法定位 Windows 应用数据目录")?
            .join("OrangeHotspot");
        fs::create_dir_all(&root).with_context(|| format!("无法创建 {}", root.display()))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn load_settings(&self) -> Settings {
        let path = self.root.join("settings.json");
        fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(settings)?;
        write_atomic(&self.root.join("settings.json"), &bytes)
    }

    pub fn load_devices(&self) -> DeviceBook {
        let path = self.root.join("devices.json");
        fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<DeviceBook>(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save_devices(&self, devices: &DeviceBook) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(devices)?;
        write_atomic(&self.root.join("devices.json"), &bytes)
    }

    /// 使用当前 Windows 用户的 DPAPI 解密热点密码，其他用户无法直接读取密文。
    pub fn load_password(&self) -> Result<String> {
        let path = self.root.join("secret.bin");
        let encrypted = fs::read(&path).with_context(|| format!("无法读取 {}", path.display()))?;
        let plain = dpapi_unprotect(&encrypted)?;
        String::from_utf8(plain).context("保存的热点密码不是有效的 UTF-8")
    }

    /// 使用当前 Windows 用户的 DPAPI 加密热点密码后再写入磁盘。
    pub fn save_password(&self, password: &str) -> Result<()> {
        let encrypted = dpapi_protect(password.as_bytes())?;
        write_atomic(&self.root.join("secret.bin"), &encrypted)
    }

    /// 首次运行生成随机密码，避免所有安装共用弱默认值。
    pub fn ensure_password(&self, settings: &mut Settings) {
        if settings.hotspot.passphrase.is_empty() {
            let saved = self.load_password().ok();
            let candidate = saved.unwrap_or_else(|| random_password(12));
            settings.hotspot.passphrase = candidate;
        }
        if settings.hotspot.validate().is_err() {
            settings.hotspot.passphrase = random_password(12);
        }
        if settings.hotspot.ssid.trim().is_empty() {
            settings.hotspot.ssid = "热橙热点".into();
        }
    }

    pub fn append_log(&self, message: &str) {
        use std::io::Write;
        let path = self.root.join("orange-hotspot.log");
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
            let _ = writeln!(file, "[{now}] {message}");
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes).with_context(|| format!("无法写入 {}", temporary.display()))?;
    fs::rename(&temporary, path).with_context(|| format!("无法保存 {}", path.display()))?;
    Ok(())
}

pub fn random_password(length: usize) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut rng = rand::thread_rng();
    (0..length)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

pub fn random_token() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(28)
        .map(char::from)
        .collect()
}

fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain
            .len()
            .try_into()
            .context("待加密数据长度超出 DPAPI 限制")?,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .context("Windows DPAPI 加密失败")?;
    let result = unsafe { copy_and_free_blob(&output) };
    result.context("DPAPI 返回了无效密文")
}

fn dpapi_unprotect(encrypted: &[u8]) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: encrypted
            .len()
            .try_into()
            .context("密文长度超出 DPAPI 限制")?,
        pbData: encrypted.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .context("Windows DPAPI 解密失败，可能已更换 Windows 用户")?;
    let result = unsafe { copy_and_free_blob(&output) };
    result.context("DPAPI 返回了无效明文")
}

unsafe fn copy_and_free_blob(blob: &CRYPT_INTEGER_BLOB) -> Option<Vec<u8>> {
    if blob.pbData.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(blob.pbData, blob.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(Some(HLOCAL(blob.pbData.cast())));
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_passwords_are_valid() {
        for _ in 0..20 {
            let password = random_password(12);
            assert_eq!(password.len(), 12);
            let config = crate::model::HotspotConfig {
                ssid: "测试热点".into(),
                passphrase: password,
                band: crate::model::BandPreference::Auto,
            };
            assert!(config.validate().is_ok());
        }
    }

    #[test]
    fn dpapi_round_trip_for_current_user() {
        let source = b"OrangeHotspot-test-password";
        let encrypted = dpapi_protect(source).expect("DPAPI encrypt");
        assert_ne!(encrypted, source);
        assert_eq!(dpapi_unprotect(&encrypted).expect("DPAPI decrypt"), source);
    }
}
