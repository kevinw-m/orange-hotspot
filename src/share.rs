use crate::storage::random_token;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::header::{self, HeaderValue};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use std::path::{Path as FsPath, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::UNIX_EPOCH;
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

const SHARE_HTML: &str = include_str!("web/share.html");

pub struct ShareRuntime {
    enabled: AtomicBool,
    token: RwLock<String>,
    folder: RwLock<PathBuf>,
    port: AtomicU64,
    max_upload_bytes: AtomicU64,
    upload_count: AtomicU64,
    upload_bytes: AtomicU64,
    last_upload: RwLock<Option<String>>,
}

impl ShareRuntime {
    /// 创建互传状态；服务进程启动后由绑定结果回填实际监听端口。
    pub fn new(folder: PathBuf, max_upload_mb: u64) -> Self {
        Self {
            enabled: AtomicBool::new(false),
            token: RwLock::new(random_token()),
            folder: RwLock::new(folder),
            port: AtomicU64::new(0),
            max_upload_bytes: AtomicU64::new(max_upload_mb.max(1).saturating_mul(1024 * 1024)),
            upload_count: AtomicU64::new(0),
            upload_bytes: AtomicU64::new(0),
            last_upload: RwLock::new(None),
        }
    }

    pub fn set_enabled(&self, enabled: bool) -> String {
        if enabled {
            let token = random_token();
            if let Ok(mut guard) = self.token.write() {
                *guard = token.clone();
            }
            self.enabled.store(true, Ordering::Release);
            token
        } else {
            self.enabled.store(false, Ordering::Release);
            self.token
                .read()
                .map(|value| value.clone())
                .unwrap_or_default()
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    pub fn token(&self) -> String {
        self.token
            .read()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    pub fn set_folder(&self, folder: PathBuf) {
        if let Ok(mut guard) = self.folder.write() {
            *guard = folder;
        }
    }

    pub fn folder(&self) -> PathBuf {
        self.folder
            .read()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    pub fn set_port(&self, port: u16) {
        self.port.store(port as u64, Ordering::Release);
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Acquire) as u16
    }

    pub fn set_max_upload_mb(&self, megabytes: u64) {
        self.max_upload_bytes.store(
            megabytes.max(1).saturating_mul(1024 * 1024),
            Ordering::Release,
        );
    }

    pub fn upload_stats(&self) -> (u64, u64, Option<String>) {
        (
            self.upload_count.load(Ordering::Relaxed),
            self.upload_bytes.load(Ordering::Relaxed),
            self.last_upload.read().ok().and_then(|value| value.clone()),
        )
    }

    pub fn share_url(&self, host: &str) -> String {
        format!("http://{}:{}/s/{}/", host, self.port(), self.token())
    }

    fn authorized(&self, candidate: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }
        secure_eq(self.token().as_bytes(), candidate.as_bytes())
    }

    fn record_upload(&self, name: &str, bytes: u64) {
        self.upload_count.fetch_add(1, Ordering::Relaxed);
        self.upload_bytes.fetch_add(bytes, Ordering::Relaxed);
        if let Ok(mut value) = self.last_upload.write() {
            *value = Some(name.to_owned());
        }
    }
}

/// 在回环地址上探测一个空闲端口；此阶段不会触发 Windows 防火墙通知。
pub fn choose_available_port(preferred_port: u16) -> std::io::Result<u16> {
    let mut last_error = None;
    for offset in 0..20u16 {
        let port = preferred_port.saturating_add(offset);
        match std::net::TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => {
                let actual = listener.local_addr()?.port();
                return Ok(actual);
            }
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| std::io::Error::other("无可用端口")))
}

/// 在独立 Tokio 运行时中绑定并启动互传 HTTP 服务；仅在用户明确开启互传后调用。
pub fn start_server(runtime: Arc<ShareRuntime>, port: u16) -> std::io::Result<()> {
    let listener = std::net::TcpListener::bind(("0.0.0.0", port))?;
    listener.set_nonblocking(true)?;
    runtime.set_port(port);

    let server_runtime = runtime.clone();
    std::thread::Builder::new()
        .name("hotspot-file-share".into())
        .spawn(move || {
            let Ok(tokio_runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            tokio_runtime.block_on(async move {
                let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
                    return;
                };
                let _ = axum::serve(listener, router(server_runtime)).await;
            });
        })?;
    Ok(())
}

pub fn router(runtime: Arc<ShareRuntime>) -> Router {
    Router::new()
        .route("/", get(not_found))
        .route("/s/{token}", get(redirect_to_slash))
        .route("/s/{token}/", get(index))
        .route("/s/{token}/api/files", get(list_files))
        .route("/s/{token}/api/upload", post(upload_file))
        .route("/s/{token}/download/{name}", get(download_file))
        .layer(DefaultBodyLimit::max(4097usize * 1024 * 1024))
        .with_state(runtime)
}

async fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

async fn redirect_to_slash(
    State(runtime): State<Arc<ShareRuntime>>,
    Path(token): Path<String>,
) -> Response {
    if !runtime.authorized(&token) {
        return not_found().await;
    }
    let location = format!("/s/{token}/");
    let mut response = StatusCode::PERMANENT_REDIRECT.into_response();
    if let Ok(value) = HeaderValue::from_str(&location) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

async fn index(State(runtime): State<Arc<ShareRuntime>>, Path(token): Path<String>) -> Response {
    if !runtime.authorized(&token) {
        return not_found().await;
    }
    secure_headers(Html(SHARE_HTML).into_response())
}

#[derive(Serialize)]
struct FileItem {
    name: String,
    size: u64,
    modified: String,
}

#[derive(Serialize)]
struct FilesResponse {
    files: Vec<FileItem>,
    max_upload_mb: u64,
}

async fn list_files(
    State(runtime): State<Arc<ShareRuntime>>,
    Path(token): Path<String>,
) -> Response {
    if !runtime.authorized(&token) {
        return not_found().await;
    }
    match read_file_list(&runtime.folder()).await {
        Ok(files) => {
            let max_upload_mb = runtime
                .max_upload_bytes
                .load(Ordering::Relaxed)
                .max(1024 * 1024)
                / (1024 * 1024);
            secure_headers(
                Json(FilesResponse {
                    files,
                    max_upload_mb,
                })
                .into_response(),
            )
        }
        Err(error) => secure_headers(
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error })),
            )
                .into_response(),
        ),
    }
}

async fn read_file_list(folder: &FsPath) -> Result<Vec<FileItem>, String> {
    tokio::fs::create_dir_all(folder)
        .await
        .map_err(|error| format!("无法打开共享目录：{error}"))?;
    let mut reader = tokio::fs::read_dir(folder)
        .await
        .map_err(|error| format!("无法读取共享目录：{error}"))?;
    let mut files = Vec::new();
    while let Some(entry) = reader
        .next_entry()
        .await
        .map_err(|error| format!("读取文件列表失败：{error}"))?
    {
        if files.len() >= 500 {
            break;
        }
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let Ok(metadata) = entry.metadata().await else {
            continue;
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .and_then(|duration| {
                chrono::DateTime::<chrono::Utc>::from_timestamp(duration.as_secs() as i64, 0)
            })
            .map(|time| {
                time.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "未知时间".into());
        files.push(FileItem {
            name,
            size: metadata.len(),
            modified,
        });
    }
    files.sort_by(|left, right| right.modified.cmp(&left.modified));
    Ok(files)
}

async fn upload_file(
    State(runtime): State<Arc<ShareRuntime>>,
    Path(token): Path<String>,
    mut multipart: Multipart,
) -> Response {
    if !runtime.authorized(&token) {
        return not_found().await;
    }
    let folder = runtime.folder();
    if let Err(error) = tokio::fs::create_dir_all(&folder).await {
        return api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("无法创建共享目录：{error}"),
        );
    }
    let max_bytes = runtime.max_upload_bytes.load(Ordering::Relaxed);
    let mut uploaded: Vec<(String, u64)> = Vec::new();

    while let Ok(Some(field)) = multipart.next_field().await {
        let Some(original_name) = field.file_name().map(str::to_owned) else {
            continue;
        };
        let safe_name = sanitize_upload_name(&original_name);
        let temporary = folder.join(format!(".upload-{}.part", Uuid::new_v4()));
        let mut output = match tokio::fs::File::create(&temporary).await {
            Ok(file) => file,
            Err(error) => {
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("无法创建上传文件：{error}"),
                );
            }
        };
        let mut total = 0u64;
        let mut field = field;
        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    total = total.saturating_add(chunk.len() as u64);
                    if total > max_bytes {
                        drop(output);
                        let _ = tokio::fs::remove_file(&temporary).await;
                        return api_error(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            format!("文件超过本机设置的 {} MB 上限", max_bytes / 1024 / 1024),
                        );
                    }
                    if let Err(error) = output.write_all(&chunk).await {
                        drop(output);
                        let _ = tokio::fs::remove_file(&temporary).await;
                        return api_error(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            format!("写入上传文件失败：{error}"),
                        );
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    drop(output);
                    let _ = tokio::fs::remove_file(&temporary).await;
                    return api_error(StatusCode::BAD_REQUEST, format!("上传数据不完整：{error}"));
                }
            }
        }
        if let Err(error) = output.flush().await {
            drop(output);
            let _ = tokio::fs::remove_file(&temporary).await;
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("保存上传文件失败：{error}"),
            );
        }
        drop(output);
        match persist_without_overwrite(&temporary, &folder, &safe_name).await {
            Ok(final_path) => {
                let final_name = final_path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or(&safe_name)
                    .to_owned();
                runtime.record_upload(&final_name, total);
                uploaded.push((final_name, total));
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&temporary).await;
                return api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
            }
        }
    }
    if uploaded.is_empty() {
        return api_error(StatusCode::BAD_REQUEST, "请求中没有文件".into());
    }
    let response_files: Vec<serde_json::Value> = uploaded
        .iter()
        .map(|(name, size)| serde_json::json!({ "name": name, "size": size }))
        .collect();
    let (first_name, first_size) = &uploaded[0];
    secure_headers(
        (
            StatusCode::CREATED,
            Json(serde_json::json!({
                "name": first_name,
                "size": first_size,
                "count": uploaded.len(),
                "files": response_files
            })),
        )
            .into_response(),
    )
}

async fn persist_without_overwrite(
    temporary: &FsPath,
    folder: &FsPath,
    safe_name: &str,
) -> Result<PathBuf, String> {
    for index in 1..=10_000u32 {
        let candidate = numbered_name(safe_name, index);
        let destination = folder.join(&candidate);
        if destination.exists() {
            continue;
        }
        match tokio::fs::rename(temporary, &destination).await {
            Ok(()) => return Ok(destination),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("无法保存上传文件：{error}")),
        }
    }
    Err("同名文件过多，无法生成安全的保存名称".into())
}

async fn download_file(
    State(runtime): State<Arc<ShareRuntime>>,
    Path((token, name)): Path<(String, String)>,
) -> Response {
    if !runtime.authorized(&token) {
        return not_found().await;
    }
    if !is_safe_existing_name(&name) {
        return not_found().await;
    }
    let path = runtime.folder().join(&name);
    let Ok(metadata) = tokio::fs::symlink_metadata(&path).await else {
        return not_found().await;
    };
    if !metadata.file_type().is_file() {
        return not_found().await;
    }
    let Ok(file) = tokio::fs::File::open(&path).await else {
        return not_found().await;
    };
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);
    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::OK;
    let content_type = content_type_for(&name);
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    let encoded = urlencoding::encode(&name);
    let fallback_ext = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| {
            format!(
                ".{}",
                value
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(8)
                    .collect::<String>()
            )
        })
        .unwrap_or_default();
    if let Ok(value) = HeaderValue::from_str(&format!(
        "attachment; filename=\"download{}\"; filename*=UTF-8''{}",
        fallback_ext, encoded
    )) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    secure_headers(response)
}

fn content_type_for(name: &str) -> &'static str {
    match FsPath::new(name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" | "md" | "log" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

fn api_error(status: StatusCode, message: String) -> Response {
    secure_headers((status, Json(serde_json::json!({ "error": message }))).into_response())
}

fn secure_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none'",
        ),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn secure_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

/// 把上传文件名收敛为单层文件名，阻止路径穿越和 Windows 保留字符。
pub fn sanitize_upload_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .filter(|character| {
            !character.is_control()
                && !matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
        })
        .collect();
    let trimmed = cleaned.trim_matches(['.', ' ']);
    let mut result = if trimmed.is_empty() {
        format!("file-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"))
    } else {
        trimmed.to_owned()
    };
    while result.len() > 160 {
        if result.pop().is_none() {
            break;
        }
    }
    if is_windows_reserved_name(&result) {
        result.insert(0, '_');
    }
    result
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn is_safe_existing_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.chars().any(|character| {
            character.is_control()
                || matches!(
                    character,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                )
        })
        && name == sanitize_upload_name(name)
}

fn numbered_name(name: &str, index: u32) -> String {
    if index <= 1 {
        return name.to_owned();
    }
    let path = FsPath::new(name);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(name);
    match path.extension().and_then(|value| value.to_str()) {
        Some(extension) => format!("{stem} ({index}).{extension}"),
        None => format!("{stem} ({index})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[test]
    fn upload_names_cannot_escape_the_share_folder() {
        assert_eq!(sanitize_upload_name("../../秘密.txt"), "秘密.txt");
        assert_eq!(sanitize_upload_name(r"..\..\notes.md"), "notes.md");
        assert_eq!(sanitize_upload_name("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_upload_name("  .  "), sanitize_upload_name(""));
        assert_eq!(sanitize_upload_name("a:b*c?.txt"), "abc.txt");
        assert!(!is_safe_existing_name("../settings.json"));
    }

    #[test]
    fn numbered_names_stay_in_same_folder() {
        assert_eq!(numbered_name("photo.jpg", 2), "photo (2).jpg");
        assert_eq!(numbered_name("README", 3), "README (3)");
    }

    #[tokio::test]
    async fn disabled_server_does_not_reveal_files() {
        let runtime = Arc::new(ShareRuntime::new(std::env::temp_dir(), 8));
        let token = runtime.token();
        let response = router(runtime)
            .oneshot(
                Request::builder()
                    .uri(format!("/s/{token}/api/files"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn enabled_server_requires_the_current_token() {
        let runtime = Arc::new(ShareRuntime::new(std::env::temp_dir(), 8));
        let token = runtime.set_enabled(true);
        let wrong = router(runtime.clone())
            .oneshot(
                Request::builder()
                    .uri("/s/not-the-token/api/files")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong.status(), StatusCode::NOT_FOUND);

        let correct = router(runtime)
            .oneshot(
                Request::builder()
                    .uri(format!("/s/{token}/api/files"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(correct.status(), StatusCode::OK);
        let body = axum::body::to_bytes(correct.into_body(), 1024 * 1024)
            .await
            .unwrap();
        assert!(std::str::from_utf8(&body).unwrap().contains("\"files\""));
    }

    #[tokio::test]
    async fn upload_stays_bounded_and_is_visible_to_listing() {
        let root = tempfile::tempdir().unwrap();
        let runtime = Arc::new(ShareRuntime::new(root.path().to_owned(), 1));
        let token = runtime.set_enabled(true);
        let boundary = "orange-boundary";
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"../hello.txt\"\r\nContent-Type: text/plain\r\n\r\nhello phone\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"photo notes.txt\"\r\nContent-Type: text/plain\r\n\r\nsecond file\r\n\
             --{boundary}--\r\n"
        );
        let response = router(runtime.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/s/{token}/api/upload"))
                    .header(
                        "content-type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(
            tokio::fs::read_to_string(root.path().join("hello.txt"))
                .await
                .unwrap(),
            "hello phone"
        );
        assert_eq!(
            tokio::fs::read_to_string(root.path().join("photo notes.txt"))
                .await
                .unwrap(),
            "second file"
        );
        assert_eq!(runtime.upload_stats().0, 2);
    }
}
