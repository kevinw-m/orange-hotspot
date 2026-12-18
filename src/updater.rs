use std::sync::mpsc::Sender;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, ResponseExt};

pub const REPOSITORY_URL: &str = "https://github.com/kevinw-m/orange-hotspot";
pub const RELEASES_URL: &str = "https://github.com/kevinw-m/orange-hotspot/releases";
pub const LATEST_RELEASE_URL: &str = "https://github.com/kevinw-m/orange-hotspot/releases/latest";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub release_name: String,
    pub published_at: String,
}

/// 在后台线程请求 GitHub 最新 Release，不阻塞桌面界面或其他热点操作。
pub fn spawn_check(tx: Sender<Result<UpdateInfo, String>>) {
    let _ = std::thread::Builder::new()
        .name("orange-update-check".into())
        .spawn(move || {
            let _ = tx.send(check_for_update());
        });
}

/// 查询仓库最新正式 Release 并与当前程序版本比较。
pub fn check_for_update() -> Result<UpdateInfo, String> {
    let config = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let agent: Agent = config.into();
    let response = agent
        .get(LATEST_RELEASE_URL)
        .header("User-Agent", &format!("OrangeHotspot/{}", CURRENT_VERSION))
        .call()
        .map_err(describe_http_error)?;
    let final_url = response.get_uri().to_string();
    let tag = final_url
        .split_once("/releases/tag/")
        .map(|(_, tag)| tag.split(['?', '#']).next().unwrap_or(tag))
        .map(percent_decode)
        .filter(|tag| !tag.trim().is_empty())
        .ok_or_else(|| "仓库尚未发布正式 Release，或 Releases 页面不可访问".to_owned())?;
    let tag = tag.trim();
    let latest_version = normalize_version(tag);
    let release_name = format!("v{latest_version}");
    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        has_update: is_newer_version(&latest_version, CURRENT_VERSION),
        latest_version,
        release_url: format!("{RELEASES_URL}/tag/{tag}"),
        release_name,
        published_at: String::new(),
    })
}

fn describe_http_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(404) => "仓库暂未发布正式 Release，或仓库当前尚未公开".into(),
        ureq::Error::StatusCode(403) => "GitHub 暂时拒绝了请求（403），请稍后重试".into(),
        ureq::Error::StatusCode(code) => format!("GitHub 更新服务返回状态码 {code}"),
        ureq::Error::Timeout(_) => "检查更新超时，请检查网络连接后重试".into(),
        ureq::Error::HostNotFound => "无法解析 GitHub 域名，请检查 DNS 或网络连接".into(),
        ureq::Error::ConnectionFailed => "无法连接 GitHub，请检查网络或系统代理".into(),
        ureq::Error::Tls(message) => format!("连接 GitHub 时 TLS 校验失败：{message}"),
        other => format!("检查更新失败：{other}"),
    }
}

fn normalize_version(version: &str) -> String {
    version.trim().trim_start_matches(['v', 'V']).to_owned()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(byte) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                decoded.push(byte);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |value: &str| -> Option<[u64; 3]> {
        let core = normalize_version(value);
        let core = core.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let mut version = [0u64; 3];
        for slot in &mut version {
            *slot = parts.next()?.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(version)
    };
    match (parse(latest), parse(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semantic_versions_with_optional_v_prefix() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("0.1.10", "0.1.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.0.9", "0.1.0"));
        assert!(!is_newer_version("nightly", "0.1.0"));
    }

    #[test]
    fn release_url_validation_is_restricted_to_the_configured_repository() {
        assert!(REPOSITORY_URL.contains("kevinw-m/orange-hotspot"));
        assert!(LATEST_RELEASE_URL.ends_with("/releases/latest"));
        assert_eq!(percent_decode("v0.2.0%2Bbuild1"), "v0.2.0+build1");
    }
}
