//! Responses 会话亲和性（施工 RCA-1）：首次发送时单独建线程编号，恢复会话时读回。主请求和旁路请求可能同时到，
//! 在阻塞线程里只取一次。分叉有自己的会话目录，不沿用换请求头模板的种子。

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use miyu_models::provider::Provider;
use uuid::Uuid;

use super::base::Ready;
use crate::TARGET;
use crate::blocking::blocking;

/// 在同一个会话端口上共用的 Responses 线程。不启用时不碰磁盘。
pub(super) struct Thread {
    dir: PathBuf,
    id: OnceLock<Option<String>>,
}

impl Thread {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            id: OnceLock::new(),
        }
    }

    /// 文件读写失败时照原样发，不拿本机会话编号顶替，也不把手写的头复制进请求体。
    pub(super) async fn apply(self: &Arc<Self>, ready: &mut Ready, provider: &Provider) {
        if self.id.get().is_none() {
            let thread = Arc::clone(self);
            blocking(move || {
                thread.id.get_or_init(|| match load(&thread.dir.join("responses-thread-id")) {
                    Ok(id) => Some(id),
                    Err(error) => {
                        tracing::warn!(target: TARGET, error = %error, "Responses thread ID unavailable");
                        None
                    }
                });
            }).await;
        }
        let Some(Some(id)) = self.id.get() else {
            return;
        };
        // 比对模板名，连发送时才填的头也照用户或档案的配置（PH-3）。
        let configured = |name: &str| {
            provider
                .headers
                .keys()
                .any(|key| key.eq_ignore_ascii_case(name))
        };
        for name in ["Session-Id", "Thread-Id"] {
            if !configured(name) {
                ready.endpoint.headers.push((name.to_string(), id.clone()));
            }
        }
        if !configured("User-Agent") {
            ready.endpoint.headers.push((
                "User-Agent".to_string(),
                default_user_agent().await.to_string(),
            ));
        }
        ready.call.prompt_cache_key = Some(id.clone());
    }
}

/// 照交互式 Codex CLI 0.177.4 的格式。核心可能没有终端，也不探测 Codex 的安装或配置。
async fn default_user_agent() -> &'static str {
    static UA: OnceLock<String> = OnceLock::new();
    if let Some(ua) = UA.get() {
        return ua;
    }
    blocking(|| {
        UA.get_or_init(|| {
            let version = include_str!("../../../../resources/models/codex-cli-version.txt").trim();
            let os = miyu_store::env::os_name().replace(|c: char| !matches!(c, ' '..='~'), "_");
            let arch = std::env::consts::ARCH;
            format!("codex-tui/{version} ({os}; {arch}) unknown (codex-tui; {version})")
        })
        .as_str()
    })
    .await
}

/// 只在没有文件时建，不覆盖已有编号。只接受本功能写出的标准 UUIDv7 文本。
fn load(path: &Path) -> io::Result<String> {
    match File::create_new(path) {
        Ok(mut file) => {
            let id = Uuid::now_v7().to_string();
            file.write_all(id.as_bytes())?;
            return Ok(id);
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let meta = fs::symlink_metadata(path)?;
    if meta.is_file() && meta.len() == 36 {
        let text = fs::read_to_string(path)?;
        if let Ok(id) = Uuid::parse_str(&text)
            && id.get_version_num() == 7
            && id.get_variant() == uuid::Variant::RFC4122
            && id.to_string() == text
        {
            return Ok(text);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid Responses thread ID",
    ))
}
