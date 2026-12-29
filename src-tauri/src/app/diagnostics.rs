use crate::app::adb::parse::parse_adb_devices;
use crate::app::adb::paths::sanitize_filename_component;
use crate::app::adb::runner::run_adb;
use crate::app::config::{load_config, AppConfig};
use crate::app::error::AppError;
use crate::app::ios;
use crate::app::logging::{
    active_log_path, read_recent_app_logs, redact_sensitive_text, resolve_log_dir,
    sanitize_log_field, DEFAULT_DIAGNOSTICS_LOG_TAIL_BYTES,
};
use crate::app::models::{DeviceSummary, FrontendErrorRecord, IosToolsInfo};
use chrono::Utc;
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use tracing::warn;
use zip::write::FileOptions;

const MAX_DIAGNOSTICS_FRONTEND_ERRORS: usize = 200;

#[derive(Debug, Serialize)]
struct DiagnosticsManifest {
    app_version: &'static str,
    os: &'static str,
    arch: &'static str,
    timestamp_utc: String,
    trace_id: String,
    adb_program: String,
    config_error: Option<String>,
}

#[derive(Debug, Serialize)]
struct DevicesPayload {
    parsed: Vec<DeviceSummary>,
    raw_stdout: String,
    raw_stderr: String,
    exit_code: Option<i32>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct IosDiagnosticsPayload {
    tools: IosToolsInfo,
    discovered_serials: Vec<String>,
    discovery_error: Option<String>,
}

#[derive(Debug, Serialize)]
struct LogsDiagnosticsPayload {
    log_dir: String,
    active_log_path: String,
    app_log_included: bool,
    app_log_truncated: bool,
    app_log_bytes: usize,
    app_log_error: Option<String>,
    frontend_error_count: usize,
}

#[derive(Debug, Serialize)]
struct DiagnosticsPayload {
    manifest: DiagnosticsManifest,
    command_history: Vec<String>,
    devices: DevicesPayload,
    ios: IosDiagnosticsPayload,
    logs: LogsDiagnosticsPayload,
}

fn resolve_output_dir(
    config: Option<&AppConfig>,
    output_dir: Option<String>,
) -> Result<String, String> {
    if let Some(dir) = output_dir
        .as_ref()
        .map(|value| value.trim())
        .filter(|v| !v.is_empty())
    {
        return Ok(dir.to_string());
    }
    if let Some(config) = config {
        if !config.output_path.trim().is_empty() {
            return Ok(config.output_path.clone());
        }
        if !config.file_gen_output_path.trim().is_empty() {
            return Ok(config.file_gen_output_path.clone());
        }
    }
    Ok(std::env::temp_dir()
        .join("lazy_blacktea_diagnostics")
        .to_string_lossy()
        .to_string())
}

fn sanitize_frontend_errors(records: Option<Vec<FrontendErrorRecord>>) -> Vec<FrontendErrorRecord> {
    records
        .unwrap_or_default()
        .into_iter()
        .take(MAX_DIAGNOSTICS_FRONTEND_ERRORS)
        .map(|record| FrontendErrorRecord {
            id: sanitize_log_field(&record.id, 120),
            title: redact_sensitive_text(&sanitize_log_field(&record.title, 160)),
            source: sanitize_log_field(&record.source, 120),
            message: redact_sensitive_text(&sanitize_log_field(&record.message, 1200)),
            code: record
                .code
                .as_deref()
                .map(|value| sanitize_log_field(value, 80))
                .filter(|value| !value.is_empty()),
            trace_id: record
                .trace_id
                .as_deref()
                .map(|value| sanitize_log_field(value, 120))
                .filter(|value| !value.is_empty()),
            serial: record
                .serial
                .as_deref()
                .map(|value| sanitize_log_field(value, 120))
                .filter(|value| !value.is_empty()),
            route: record
                .route
                .as_deref()
                .map(|value| redact_sensitive_text(&sanitize_log_field(value, 240)))
                .filter(|value| !value.is_empty()),
            created_at: record.created_at,
        })
        .collect()
}

pub fn export_diagnostics_bundle(
    adb_program: &str,
    output_dir: Option<String>,
    frontend_errors: Option<Vec<FrontendErrorRecord>>,
    trace_id: &str,
) -> Result<PathBuf, AppError> {
    let (config, config_error) = match load_config(trace_id) {
        Ok(config) => (Some(config), None),
        Err(err) => {
            warn!(trace_id = %trace_id, error = %err, "Failed to load config for diagnostics");
            (None, Some(err.to_string()))
        }
    };

    let resolved_dir = resolve_output_dir(config.as_ref(), output_dir)
        .map_err(|message| AppError::validation(message, trace_id))?;
    fs::create_dir_all(&resolved_dir)
        .map_err(|err| AppError::system(format!("Failed to create output dir: {err}"), trace_id))?;

    let timestamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let safe_trace = sanitize_filename_component(trace_id);
    let trace_short = safe_trace.chars().take(8).collect::<String>();
    let filename = format!("diagnostics_{}_{}.zip", timestamp, trace_short);
    let bundle_path = PathBuf::from(&resolved_dir).join(&filename);
    let temp_bundle_path = PathBuf::from(&resolved_dir).join(format!(".{filename}.tmp"));

    let manifest = DiagnosticsManifest {
        app_version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        timestamp_utc: Utc::now().to_rfc3339(),
        trace_id: trace_id.to_string(),
        adb_program: adb_program.to_string(),
        config_error,
    };

    let command_history = config
        .as_ref()
        .map(|cfg| {
            cfg.command_history
                .iter()
                .map(|entry| redact_sensitive_text(entry))
                .collect()
        })
        .unwrap_or_default();

    let mut devices_payload = DevicesPayload {
        parsed: Vec::new(),
        raw_stdout: String::new(),
        raw_stderr: String::new(),
        exit_code: None,
        error: None,
    };
    let args = vec!["devices".to_string(), "-l".to_string()];
    match run_adb(adb_program, &args, trace_id) {
        Ok(output) => {
            devices_payload.exit_code = output.exit_code;
            devices_payload.raw_stdout = output.stdout.clone();
            devices_payload.raw_stderr = output.stderr.clone();
            devices_payload.parsed = parse_adb_devices(&output.stdout);
        }
        Err(err) => {
            warn!(
                trace_id = %trace_id,
                error = %err.error,
                code = %err.code,
                "Failed to run adb devices for diagnostics"
            );
            devices_payload.error = Some(err.error);
        }
    }

    let ios_tools = ios::check_ios_tools_force(trace_id);
    let mut ios_serials = Vec::new();
    let mut ios_discovery_error = None;
    let discovered = ios::discover_ios_devices(trace_id);
    if discovered.is_empty() && !ios_tools.idevice_id.available && !ios_tools.devicectl.available {
        ios_discovery_error = Some(
            "No iOS discovery tools available (install Xcode devicectl or libimobiledevice)."
                .to_string(),
        );
    }
    for device in discovered {
        ios_serials.push(device.summary.serial);
    }

    let sanitized_frontend_errors = sanitize_frontend_errors(frontend_errors);
    let (recent_logs, app_log_error) =
        match read_recent_app_logs(DEFAULT_DIAGNOSTICS_LOG_TAIL_BYTES) {
            Ok(content) => (content, None),
            Err(err) => {
                warn!(trace_id = %trace_id, error = %err, "Failed to read app log for diagnostics");
                (None, Some(err))
            }
        };

    let logs_payload = LogsDiagnosticsPayload {
        log_dir: resolve_log_dir().to_string_lossy().to_string(),
        active_log_path: active_log_path().to_string_lossy().to_string(),
        app_log_included: recent_logs.is_some(),
        app_log_truncated: recent_logs.as_ref().map(|r| r.truncated).unwrap_or(false),
        app_log_bytes: recent_logs.as_ref().map(|r| r.content.len()).unwrap_or(0),
        app_log_error,
        frontend_error_count: sanitized_frontend_errors.len(),
    };

    let payload = DiagnosticsPayload {
        manifest,
        command_history,
        devices: devices_payload,
        ios: IosDiagnosticsPayload {
            tools: ios_tools,
            discovered_serials: ios_serials,
            discovery_error: ios_discovery_error,
        },
        logs: logs_payload,
    };

    let json = serde_json::to_vec_pretty(&payload).map_err(|err| {
        AppError::system(
            format!("Failed to serialize diagnostics payload: {err}"),
            trace_id,
        )
    })?;

    let frontend_errors_json =
        serde_json::to_vec_pretty(&sanitized_frontend_errors).map_err(|err| {
            AppError::system(
                format!("Failed to serialize frontend error records: {err}"),
                trace_id,
            )
        })?;

    let write_res: Result<(), AppError> = (|| {
        let file = fs::File::create(&temp_bundle_path)
            .map_err(|err| AppError::system(format!("Failed to create bundle: {err}"), trace_id))?;
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("diagnostics.json", FileOptions::<()>::default())
            .map_err(|err| AppError::system(format!("Failed to write bundle: {err}"), trace_id))?;
        zip.write_all(&json)
            .map_err(|err| AppError::system(format!("Failed to write bundle: {err}"), trace_id))?;

        zip.start_file("frontend_errors.json", FileOptions::<()>::default())
            .map_err(|err| AppError::system(format!("Failed to write bundle: {err}"), trace_id))?;
        zip.write_all(&frontend_errors_json)
            .map_err(|err| AppError::system(format!("Failed to write bundle: {err}"), trace_id))?;

        if let Some(app_log) = recent_logs {
            zip.start_file("app.log", FileOptions::<()>::default())
                .map_err(|err| {
                    AppError::system(format!("Failed to write bundle: {err}"), trace_id)
                })?;
            zip.write_all(app_log.content.as_bytes()).map_err(|err| {
                AppError::system(format!("Failed to write bundle: {err}"), trace_id)
            })?;
        }

        zip.finish().map_err(|err| {
            AppError::system(format!("Failed to finalize bundle: {err}"), trace_id)
        })?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&temp_bundle_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&temp_bundle_path, &bundle_path) {
        let _ = fs::remove_file(&temp_bundle_path);
        return Err(AppError::system(
            format!("Failed to finalize bundle file: {err}"),
            trace_id,
        ));
    }

    Ok(bundle_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};
    use tempfile::TempDir;

    #[test]
    fn export_succeeds_without_adb_and_includes_history_logs_and_frontend_errors() {
        let _guard = crate::app::test_env_lock();

        let dir = TempDir::new().expect("tmp");
        let config_path = dir.path().join("config.json");
        let out_dir = dir.path().join("out");
        let log_dir = dir.path().join("logs");

        let _env_guard =
            crate::app::TestEnvVarGuard::set("LAZY_BLACKTEA_CONFIG_PATH", &config_path);
        let _log_env_guard = crate::app::TestEnvVarGuard::set("LAZY_BLACKTEA_LOG_DIR", &log_dir);
        fs::create_dir_all(&log_dir).expect("mkdir logs");
        fs::write(
            log_dir.join("app.log"),
            "{\"level\":\"ERROR\",\"message\":\"Clipboard write failed\"}\n",
        )
        .expect("write app log");
        fs::write(
            &config_path,
            serde_json::json!({
                "output_path": out_dir.to_string_lossy().to_string(),
                "command_history": ["echo 1", "curl -H 'Authorization: Bearer secret_hist_99'"]
            })
            .to_string(),
        )
        .expect("write config");

        let frontend_errors = vec![FrontendErrorRecord {
            id: "err-1".to_string(),
            title: "Copy Device Info".to_string(),
            source: "devices.copy_info".to_string(),
            message: "Clipboard unavailable".to_string(),
            code: Some("ERR_SYSTEM".to_string()),
            trace_id: Some("trace-copy".to_string()),
            serial: Some("4C291FDCG0007C".to_string()),
            route: Some("/devices?access_token=topsecret".to_string()),
            created_at: 1_700_000_000_000,
        }];

        let bundle = export_diagnostics_bundle(
            "adb-does-not-exist",
            None,
            Some(frontend_errors),
            "trace-test",
        )
        .expect("bundle");

        let bytes = fs::read(&bundle).expect("read bundle");
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");

        let mut content = String::new();
        archive
            .by_name("diagnostics.json")
            .expect("diagnostics.json")
            .read_to_string(&mut content)
            .expect("read");
        assert!(content.contains("\"command_history\""));
        assert!(content.contains("echo 1"));
        assert!(content.contains("Bearer [REDACTED]"));
        assert!(!content.contains("secret_hist_99"));
        assert!(content.contains("\"trace_id\""));
        assert!(content.contains("\"ios\""));
        assert!(content.contains("\"app_log_included\": true"));
        assert!(content.contains("\"app_log_truncated\": false"));
        assert!(content.contains("\"frontend_error_count\": 1"));

        let mut frontend_json = String::new();
        archive
            .by_name("frontend_errors.json")
            .expect("frontend_errors.json")
            .read_to_string(&mut frontend_json)
            .expect("read frontend_errors");
        assert!(frontend_json.contains("Copy Device Info"));
        assert!(frontend_json.contains("devices.copy_info"));
        assert!(!frontend_json.contains("topsecret"));

        let mut app_log = String::new();
        archive
            .by_name("app.log")
            .expect("app.log")
            .read_to_string(&mut app_log)
            .expect("read app.log");
        assert!(app_log.contains("Clipboard write failed"));
    }
}
