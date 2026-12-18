use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BandPreference {
    #[default]
    Auto,
    Prefer24,
    Prefer5,
}

impl BandPreference {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动（推荐）",
            Self::Prefer24 => "2.4 GHz",
            Self::Prefer5 => "5 GHz",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    System,
    Light,
    Dark,
}

impl AppTheme {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotspotConfig {
    pub ssid: String,
    #[serde(skip)]
    pub passphrase: String,
    #[serde(default)]
    pub band: BandPreference,
}

impl HotspotConfig {
    /// 校验 Windows 移动热点对 SSID 和 WPA2 密码的限制。
    pub fn validate(&self) -> Result<(), String> {
        let ssid = self.ssid.trim();
        if ssid.is_empty() {
            return Err("WiFi 名称不能为空".into());
        }
        if ssid.len() > 32 {
            return Err("WiFi 名称不能超过 32 字节（一个汉字通常占 3 字节）".into());
        }
        if self.ssid.chars().any(char::is_control) {
            return Err("WiFi 名称不能包含控制字符".into());
        }
        let length = self.passphrase.len();
        if !(8..=63).contains(&length) {
            return Err("热点密码长度必须为 8～63 个 ASCII 字符".into());
        }
        if !self
            .passphrase
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'"')
        {
            return Err("热点密码仅支持 8～63 个 ASCII 可见字符，且不能包含双引号".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default)]
    pub theme: AppTheme,
    pub hotspot: HotspotConfig,
    pub share_folder: PathBuf,
    pub preferred_port: u16,
    pub auto_stop_enabled: bool,
    pub auto_stop_minutes: u64,
    pub auto_start: bool,
    pub launch_at_startup: bool,
    pub max_upload_mb: u64,
}

impl Default for Settings {
    fn default() -> Self {
        let root = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OrangeHotspot");
        Self {
            theme: AppTheme::System,
            hotspot: HotspotConfig {
                ssid: "热橙热点".into(),
                passphrase: String::new(),
                band: BandPreference::Auto,
            },
            share_folder: root.join("分享"),
            preferred_port: 21210,
            auto_stop_enabled: false,
            auto_stop_minutes: 30,
            auto_start: false,
            launch_at_startup: false,
            max_upload_mb: 512,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceMemory {
    pub alias: String,
    pub blocked: bool,
    pub limit_kbps: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceBook {
    pub devices: BTreeMap<String, DeviceMemory>,
}

#[derive(Clone, Debug, Default)]
pub struct HotspotClient {
    pub mac: String,
    pub ip: Option<String>,
    pub host_name: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct HotspotSnapshot {
    pub running: bool,
    pub transitional: bool,
    pub ssid: String,
    pub client_count: u32,
    pub max_clients: u32,
    pub clients: Vec<HotspotClient>,
    pub upstream_name: String,
    pub internet_access: bool,
    pub wide_area_network: bool,
    pub band_supported_24: bool,
    pub band_supported_5: bool,
    pub notice: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_defaults_do_not_auto_stop_or_launch_with_windows() {
        let settings = Settings::default();
        assert_eq!(settings.theme, AppTheme::System);
        assert!(!settings.auto_stop_enabled);
        assert!(!settings.launch_at_startup);
        assert!(!settings.auto_start);
    }

    #[test]
    fn settings_json_never_contains_the_hotspot_password() {
        let mut settings = Settings::default();
        settings.hotspot.passphrase = "NeverWriteThisPassword".into();
        let json = serde_json::to_string(&settings).unwrap();
        assert!(!json.contains("NeverWriteThisPassword"));
        assert!(!json.contains("passphrase"));
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert!(restored.hotspot.passphrase.is_empty());
    }

    #[test]
    fn theme_preference_round_trips_through_settings_json() {
        let settings = Settings {
            theme: AppTheme::Dark,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"theme\":\"dark\""));
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.theme, AppTheme::Dark);
    }
}
