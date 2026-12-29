use crate::app::adb::paths::floor_char_boundary;
use regex::Regex;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once, OnceLock};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentAppLogs {
    pub content: String,
    pub truncated: bool,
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

#[cfg(unix)]
fn restrict_unix_permissions(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn restrict_unix_permissions(_path: &Path, _mode: u32) {}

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
        restrict_unix_permissions(&dir, 0o700);
        let active_path = dir.join(APP_LOG_FILENAME);
        let current_size = fs::metadata(&active_path).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&active_path)?;
        restrict_unix_permissions(&active_path, 0o600);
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
                if let Err(err) = fs::remove_file(&backup_path) {
                    // On Windows, a concurrent reader/AV scan may hold backup_path; reopen active
                    // file instead of failing permanently.
                    let reopened = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&active_path)?;
                    self.file = Some(reopened);
                    return Err(err);
                }
            }
            if active_path.exists() {
                if let Err(err) = fs::rename(&active_path, &backup_path) {
                    let reopened = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&active_path)?;
                    self.file = Some(reopened);
                    return Err(err);
                }
                restrict_unix_permissions(&backup_path, 0o600);
            }
            let file = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&active_path)?;
            restrict_unix_permissions(&active_path, 0o600);
            self.file = Some(file);
            self.current_size = 0;
        }
        Ok(())
    }

    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Err(_err) = self.rotate_if_needed(buf.len() as u64) {
            // Fall through to append to active file so log lines are still recorded.
        }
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
            file.write_all(buf)?;
            self.current_size = self.current_size.saturating_add(buf.len() as u64);
        }
        Ok(buf.len())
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

fn install_panic_hook() {
    static PANIC_HOOK_ONCE: Once = Once::new();
    PANIC_HOOK_ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let thread_name = std::thread::current()
                .name()
                .unwrap_or("unnamed")
                .to_string();
            let location = info
                .location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "unknown".to_string());
            let payload = if let Some(msg) = info.payload().downcast_ref::<&str>() {
                (*msg).to_string()
            } else if let Some(msg) = info.payload().downcast_ref::<String>() {
                msg.clone()
            } else {
                "non-string panic payload".to_string()
            };
            error!(
                thread = %thread_name,
                location = %location,
                panic_message = %redact_sensitive_text(&sanitize_log_field(&payload, 1200)),
                "Unhandled Rust panic captured"
            );
            previous(info);
        }));
    });
}

pub fn init_logging() {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let log_dir = resolve_log_dir();
    let file_writer = match RotatingFileState::new(log_dir.clone(), MAX_LOG_FILE_BYTES) {
        Ok(state) => Some(RotatingFileMakeWriter {
            state: Arc::new(Mutex::new(state)),
        }),
        Err(err) => {
            eprintln!(
                "Warning: failed to initialize rotating log file in {}: {err}",
                log_dir.display()
            );
            None
        }
    };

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

    install_panic_hook();
}

pub fn sanitize_log_field(value: &str, max_bytes: usize) -> String {
    // Bound iteration so huge untrusted inputs cannot cause unbounded allocation before truncation.
    let mut cleaned = String::with_capacity(value.len().min(max_bytes + 16));
    let cap = max_bytes.saturating_add(64);
    for ch in value.chars() {
        let mapped = if ch.is_control() && ch != '\t' {
            ' '
        } else {
            ch
        };
        if cleaned.len() + mapped.len_utf8() > cap {
            break;
        }
        cleaned.push(mapped);
    }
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
    let normalized_title = redact_sensitive_text(&sanitize_log_field(title, 160));
    let normalized_source = sanitize_log_field(source, 120);
    let normalized_message = redact_sensitive_text(&sanitize_log_field(message, 1200));
    let normalized_route =
        sanitize_optional_field(route, 240).map(|value| redact_sensitive_text(&value));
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
        route: normalized_route,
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
    static JSON_SECRET_RE: OnceLock<Regex> = OnceLock::new();
    static KV_SECRET_RE: OnceLock<Regex> = OnceLock::new();

    let bearer_re = BEARER_RE.get_or_init(|| {
        Regex::new(r"(?i)\b((?:Bearer|Basic)\s+)[A-Za-z0-9._\-~+/]+=*").expect("regex")
    });
    let json_re = JSON_SECRET_RE.get_or_init(|| {
        Regex::new(
            r#"(?i)("[A-Za-z0-9_-]*(?:api[_-]?key|token|password|secret)"\s*:\s*")([^"]+)(")"#,
        )
        .expect("regex")
    });
    let kv_re = KV_SECRET_RE.get_or_init(|| {
        Regex::new(
            r#"(?i)\b([A-Za-z0-9_-]*(?:api[_-]?key|token|password|secret)\s*[:=]\s*['"]?)([^\s,;'"&}]+)"#,
        )
        .expect("regex")
    });

    let step1 = bearer_re.replace_all(input, "${1}[REDACTED]");
    let step2 = json_re.replace_all(&step1, "${1}[REDACTED]${3}");
    kv_re.replace_all(&step2, "${1}[REDACTED]").into_owned()
}

fn read_file_tail_bytes(path: &Path, max_bytes: usize) -> io::Result<(Vec<u8>, bool)> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let max_u64 = max_bytes as u64;
    if len <= max_u64 {
        let mut buf = Vec::with_capacity(len as usize);
        file.read_to_end(&mut buf)?;
        return Ok((buf, false));
    }
    file.seek(SeekFrom::End(-(max_u64 as i64)))?;
    let mut buf = Vec::with_capacity(max_bytes);
    file.take(max_u64).read_to_end(&mut buf)?;
    Ok((buf, true))
}

fn read_tail_from_dir(dir: &Path, max_bytes: usize) -> io::Result<Option<RecentAppLogs>> {
    if max_bytes == 0 {
        return Ok(None);
    }

    let active_path = dir.join(APP_LOG_FILENAME);
    let backup_path = dir.join(APP_LOG_BACKUP_FILENAME);

    let (active_bytes, active_truncated) = if active_path.exists() {
        read_file_tail_bytes(&active_path, max_bytes)?
    } else {
        (Vec::new(), false)
    };

    let mut truncated = active_truncated;
    let combined = if active_bytes.len() < max_bytes && backup_path.exists() {
        let remaining = max_bytes - active_bytes.len();
        let (backup_bytes, backup_truncated) = read_file_tail_bytes(&backup_path, remaining)?;
        truncated = truncated || backup_truncated;
        let mut merged = Vec::with_capacity(backup_bytes.len() + active_bytes.len());
        merged.extend_from_slice(&backup_bytes);
        merged.extend_from_slice(&active_bytes);
        merged
    } else {
        if backup_path.exists() && fs::metadata(&backup_path).map(|m| m.len()).unwrap_or(0) > 0 {
            truncated = true;
        }
        active_bytes
    };

    if combined.is_empty() {
        return Ok(None);
    }

    let slice = if truncated {
        match combined.iter().position(|b| *b == b'\n') {
            Some(pos) if pos + 1 < combined.len() => &combined[pos + 1..],
            _ => &combined[..],
        }
    } else {
        &combined[..]
    };

    let text = String::from_utf8_lossy(slice);
    Ok(Some(RecentAppLogs {
        content: redact_sensitive_text(&text),
        truncated,
    }))
}

pub fn read_recent_app_logs(max_bytes: usize) -> Result<Option<RecentAppLogs>, String> {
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
            "new-line-3 Authorization: Bearer secret123 access_token=abc999 {\"client_secret\":\"xyz789\"}\nnew-line-4\n",
        )
        .expect("write active");

        let full = read_recent_app_logs(4096)
            .expect("read")
            .expect("some logs");
        assert!(!full.truncated);
        assert!(full.content.contains("old-line-1"));
        assert!(full.content.contains("Bearer [REDACTED]"));
        assert!(full.content.contains("access_token=[REDACTED]"));
        assert!(full.content.contains("\"client_secret\":\"[REDACTED]\""));
        assert!(!full.content.contains("secret123"));
        assert!(!full.content.contains("abc999"));
        assert!(!full.content.contains("xyz789"));

        let bounded = read_recent_app_logs(32)
            .expect("bounded read")
            .expect("some tail");
        assert!(bounded.truncated);
        assert!(bounded.content.len() <= 32);
        assert!(bounded.content.contains("new-line-4"));
    }

    #[test]
    fn sanitize_frontend_error_clamps_and_strips_controls() {
        let entry = sanitize_frontend_error(
            "Copy\nFailed\r\0 token=abc",
            "clipboard.device_info",
            &format!("Bearer topsecret {}", "a".repeat(2000)),
            Some("ERR_SYSTEM"),
            Some("4C291FDCG0007C"),
            Some("/devices?refresh_token=supersecret"),
            Some("warn"),
        );
        assert!(!entry.title.contains("abc"));
        assert!(entry.title.contains("token=[REDACTED]"));
        assert_eq!(entry.level, "warn");
        assert!(!entry.message.contains("topsecret"));
        assert!(entry.message.contains("Bearer [REDACTED]"));
        assert!(entry.message.len() <= 1220);
        let route = entry.route.expect("route");
        assert!(!route.contains("supersecret"));
        assert!(route.contains("refresh_token=[REDACTED]"));
    }
}
