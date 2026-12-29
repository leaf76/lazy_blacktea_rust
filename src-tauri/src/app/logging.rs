use crate::app::adb::paths::floor_char_boundary;
use regex::Regex;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::{error, warn};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

pub const APP_LOG_FILENAME: &str = "app.log";
pub const APP_LOG_BACKUP_FILENAME: &str = "app.log.1";
pub const MAX_LOG_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub const DEFAULT_DIAGNOSTICS_LOG_TAIL_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct SanitizedFrontendError {
    pub title: String,
    pub source: String,
    pub message: String,
    pub code: Option<String>,
    pub serial: Option<String>,
    pub route: Option<String>,
    pub level: String,
}

pub fn resolve_log_dir() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("LAZY_BLACKTEA_LOG_DIR") {
        let trimmed = override_dir.to_string_lossy().trim().to_string();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(".lazy_blacktea")
        .join("logs")
}

pub fn active_log_path() -> PathBuf {
    resolve_log_dir().join(APP_LOG_FILENAME)
}

#[derive(Debug)]
struct RotatingFileState {
    dir: PathBuf,
    max_bytes: u64,
    current_size: u64,
    file: Option<File>,
}

impl RotatingFileState {
    fn new(dir: PathBuf, max_bytes: u64) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let active_path = dir.join(APP_LOG_FILENAME);
        let current_size = fs::metadata(&active_path).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&active_path)?;
        Ok(Self {
            dir,
            max_bytes: max_bytes.max(1024),
            current_size,
            file: Some(file),
        })
    }

    fn rotate_if_needed(&mut self, incoming_len: u64) -> io::Result<()> {
        if self.current_size > 0 && self.current_size.saturating_add(incoming_len) > self.max_bytes
        {
            if let Some(mut file) = self.file.take() {
                let _ = file.flush();
            }
            let active_path = self.dir.join(APP_LOG_FILENAME);
            let backup_path = self.dir.join(APP_LOG_BACKUP_FILENAME);
            if backup_path.exists() {
                let _ = fs::remove_file(&backup_path);
            }
            if active_path.exists() {
                fs::rename(&active_path, &backup_path)?;
            }
            let file = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&active_path)?;
            self.file = Some(file);
            self.current_size = 0;
        }
        Ok(())
    }

    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.rotate_if_needed(buf.len() as u64)?;
        if self.file.is_none() {
            let active_path = self.dir.join(APP_LOG_FILENAME);
            self.file = Some(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&active_path)?,
            );
        }
        if let Some(file) = self.file.as_mut() {
            let written = file.write(buf)?;
            self.current_size = self.current_size.saturating_add(written as u64);
            Ok(written)
        } else {
            Ok(buf.len())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(file) = self.file.as_mut() {
            file.flush()?;
        }
        Ok(())
    }
}

#[derive(Clone)]
struct RotatingFileMakeWriter {
    state: Arc<Mutex<RotatingFileState>>,
}

struct RotatingFileWriterGuard {
    state: Arc<Mutex<RotatingFileState>>,
}

impl Write for RotatingFileWriterGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.write_bytes(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.flush()
    }
}

impl<'a> MakeWriter<'a> for RotatingFileMakeWriter {
    type Writer = RotatingFileWriterGuard;

    fn make_writer(&'a self) -> Self::Writer {
        RotatingFileWriterGuard {
            state: Arc::clone(&self.state),
        }
    }
}

pub fn init_logging() {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let log_dir = resolve_log_dir();
    let file_writer = RotatingFileState::new(log_dir.clone(), MAX_LOG_FILE_BYTES)
        .ok()
        .map(|state| RotatingFileMakeWriter {
            state: Arc::new(Mutex::new(state)),
        });

    if let Some(writer) = file_writer {
        if cfg!(debug_assertions) {
            let stdout_layer = tracing_subscriber::fmt::layer().with_target(false);
            let file_layer = tracing_subscriber::fmt::layer()
                .json()
                .with_ansi(false)
                .with_target(false)
                .with_writer(writer);
            let _ = tracing_subscriber::registry()
                .with(env_filter)
                .with(stdout_layer)
                .with(file_layer)
                .try_init();
        } else {
            let stdout_layer = tracing_subscriber::fmt::layer().json().with_target(false);
            let file_layer = tracing_subscriber::fmt::layer()
                .json()
                .with_ansi(false)
                .with_target(false)
                .with_writer(writer);
            let _ = tracing_subscriber::registry()
                .with(env_filter)
                .with(stdout_layer)
                .with(file_layer)
                .try_init();
        }
    } else if cfg!(debug_assertions) {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .with_target(false)
            .try_init();
    } else {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .json()
            .with_target(false)
            .try_init();
    }
}

pub fn sanitize_log_field(value: &str, max_bytes: usize) -> String {
    let cleaned: String = value
        .chars()
        .map(|ch| {
            if ch.is_control() && ch != '\t' {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.len() <= max_bytes {
        return trimmed.to_string();
    }
    let end = floor_char_boundary(trimmed, max_bytes);
    trimmed[..end].to_string()
}

fn sanitize_optional_field(value: Option<&str>, max_bytes: usize) -> Option<String> {
    value.and_then(|raw| {
        let sanitized = sanitize_log_field(raw, max_bytes);
        if sanitized.is_empty() {
            None
        } else {
            Some(sanitized)
        }
    })
}

pub fn sanitize_frontend_error(
    title: &str,
    source: &str,
    message: &str,
    code: Option<&str>,
    serial: Option<&str>,
    route: Option<&str>,
    level: Option<&str>,
) -> SanitizedFrontendError {
    let normalized_title = sanitize_log_field(title, 160);
    let normalized_source = sanitize_log_field(source, 120);
    let normalized_message = redact_sensitive_text(&sanitize_log_field(message, 1200));
    let normalized_level = match level.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("warn") | Some("warning") => "warn".to_string(),
        _ => "error".to_string(),
    };

    SanitizedFrontendError {
        title: if normalized_title.is_empty() {
            "Frontend Error".to_string()
        } else {
            normalized_title
        },
        source: if normalized_source.is_empty() {
            "frontend".to_string()
        } else {
            normalized_source
        },
        message: if normalized_message.is_empty() {
            "Unexpected frontend error".to_string()
        } else {
            normalized_message
        },
        code: sanitize_optional_field(code, 80),
        serial: sanitize_optional_field(serial, 120),
        route: sanitize_optional_field(route, 240),
        level: normalized_level,
    }
}

pub fn emit_frontend_error_log(entry: &SanitizedFrontendError, trace_id: &str) {
    if entry.level == "warn" {
        warn!(
            trace_id = %trace_id,
            frontend_title = %entry.title,
            frontend_source = %entry.source,
            frontend_code = ?entry.code,
            frontend_serial = ?entry.serial,
            frontend_route = ?entry.route,
            frontend_message = %entry.message,
            "Frontend warning recorded"
        );
    } else {
        error!(
            trace_id = %trace_id,
            frontend_title = %entry.title,
            frontend_source = %entry.source,
            frontend_code = ?entry.code,
            frontend_serial = ?entry.serial,
            frontend_route = ?entry.route,
            frontend_message = %entry.message,
            "Frontend error recorded"
        );
    }
}

pub fn redact_sensitive_text(input: &str) -> String {
    static BEARER_RE: OnceLock<Regex> = OnceLock::new();
    static KV_SECRET_RE: OnceLock<Regex> = OnceLock::new();

    let bearer_re = BEARER_RE.get_or_init(|| {
        Regex::new(r"(?i)\b((?:Bearer|Basic)\s+)[A-Za-z0-9._\-~+/]+=*").expect("regex")
    });
    let kv_re = KV_SECRET_RE.get_or_init(|| {
        Regex::new(r"(?i)\b((?:api[_-]?key|token|password|secret)\s*[:=]\s*)([^\s,;]+)")
            .expect("regex")
    });

    let step1 = bearer_re.replace_all(input, "${1}[REDACTED]");
    kv_re.replace_all(&step1, "${1}[REDACTED]").into_owned()
}

fn read_tail_from_dir(dir: &Path, max_bytes: usize) -> io::Result<Option<String>> {
    if max_bytes == 0 {
        return Ok(None);
    }

    let mut combined = Vec::new();
    for name in [APP_LOG_BACKUP_FILENAME, APP_LOG_FILENAME] {
        let path = dir.join(name);
        if path.exists() {
            let bytes = fs::read(&path)?;
            combined.extend_from_slice(&bytes);
        }
    }

    if combined.is_empty() {
        return Ok(None);
    }

    let slice = if combined.len() > max_bytes {
        let start = combined.len() - max_bytes;
        let tail = &combined[start..];
        // Advance past any partial leading line so exported logs start cleanly on a line boundary.
        match tail.iter().position(|b| *b == b'\n') {
            Some(pos) if pos + 1 < tail.len() => &tail[pos + 1..],
            _ => tail,
        }
    } else {
        &combined[..]
    };

    let text = String::from_utf8_lossy(slice);
    Ok(Some(redact_sensitive_text(&text)))
}

pub fn read_recent_app_logs(max_bytes: usize) -> Result<Option<String>, String> {
    let dir = resolve_log_dir();
    read_tail_from_dir(&dir, max_bytes).map_err(|err| format!("Failed to read app logs: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn rotating_file_state_rotates_when_exceeding_limit() {
        let dir = TempDir::new().expect("tmp");
        let mut writer = RotatingFileState::new(dir.path().to_path_buf(), 1024).expect("init");

        let line = "x".repeat(600) + "\n";
        writer.write_bytes(line.as_bytes()).expect("write 1");
        writer
            .write_bytes(line.as_bytes())
            .expect("write 2 triggers rotate");
        writer.flush().expect("flush");

        let active = fs::read_to_string(dir.path().join(APP_LOG_FILENAME)).expect("active");
        let backup = fs::read_to_string(dir.path().join(APP_LOG_BACKUP_FILENAME)).expect("backup");
        assert_eq!(active, line);
        assert_eq!(backup, line);
    }

    #[test]
    fn read_recent_app_logs_reads_bounded_tail_and_redacts_secrets() {
        let _guard = crate::app::test_env_lock();
        let dir = TempDir::new().expect("tmp");
        let _env = crate::app::TestEnvVarGuard::set("LAZY_BLACKTEA_LOG_DIR", dir.path());

        fs::write(
            dir.path().join(APP_LOG_BACKUP_FILENAME),
            "old-line-1\nold-line-2\n",
        )
        .expect("write backup");
        fs::write(
            dir.path().join(APP_LOG_FILENAME),
            "new-line-3 Authorization: Bearer secret123 token=abc999\nnew-line-4\n",
        )
        .expect("write active");

        let full = read_recent_app_logs(4096)
            .expect("read")
            .expect("some logs");
        assert!(full.contains("old-line-1"));
        assert!(full.contains("Bearer [REDACTED]"));
        assert!(full.contains("token=[REDACTED]"));
        assert!(!full.contains("secret123"));
        assert!(!full.contains("abc999"));

        let bounded = read_recent_app_logs(32)
            .expect("bounded read")
            .expect("some tail");
        assert!(bounded.len() <= 32);
        assert!(bounded.contains("new-line-4"));
    }

    #[test]
    fn sanitize_frontend_error_clamps_and_strips_controls() {
        let entry = sanitize_frontend_error(
            "Copy\nFailed\r\0",
            "clipboard.device_info",
            &format!("Bearer topsecret {}", "a".repeat(2000)),
            Some("ERR_SYSTEM"),
            Some("4C291FDCG0007C"),
            Some("/devices"),
            Some("warn"),
        );
        assert_eq!(entry.title, "Copy Failed");
        assert_eq!(entry.level, "warn");
        assert!(!entry.message.contains("topsecret"));
        assert!(entry.message.contains("Bearer [REDACTED]"));
        assert!(entry.message.len() <= 1220);
    }
}
