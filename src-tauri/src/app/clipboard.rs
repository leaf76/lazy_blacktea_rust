use crate::app::error::AppError;
use crate::app::models::ClipboardWriteResult;
use tauri::{AppHandle, Runtime};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tracing::{error, info, warn};

#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::app::adb::runner::new_background_command;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::io::{Read, Write};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::process::Stdio;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
use std::time::Duration;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::time::Instant;

const MAX_CLIPBOARD_TEXT_BYTES: usize = 8 * 1024 * 1024;

#[cfg(any(target_os = "macos", target_os = "linux"))]
const CLIPBOARD_CMD_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StrategyOutcome {
    Verified,
    Mismatch(String),
    Failed(String),
}

pub fn validate_clipboard_text<'a>(text: &'a str, trace_id: &str) -> Result<&'a str, AppError> {
    if text.trim().is_empty() {
        return Err(AppError::validation("Nothing to copy.", trace_id));
    }
    if text.len() > MAX_CLIPBOARD_TEXT_BYTES {
        return Err(AppError::validation(
            "Text is too large to copy to the clipboard.",
            trace_id,
        ));
    }
    Ok(text)
}

pub fn clipboard_text_matches(expected: &str, actual: &str) -> bool {
    if expected == actual {
        return true;
    }
    normalize_newlines(expected) == normalize_newlines(actual)
}

fn normalize_newlines(value: &str) -> String {
    value.replace("\r\n", "\n")
}

pub(crate) fn run_clipboard_strategies<F>(
    text_len: usize,
    strategies: &mut [(&str, F)],
    trace_id: &str,
) -> Result<ClipboardWriteResult, AppError>
where
    F: FnMut() -> StrategyOutcome,
{
    let mut attempts: Vec<String> = Vec::with_capacity(strategies.len());

    for (method, runner) in strategies.iter_mut() {
        match runner() {
            StrategyOutcome::Verified => {
                info!(
                    trace_id = %trace_id,
                    os = std::env::consts::OS,
                    method = %method,
                    text_len = text_len,
                    verified = true,
                    "Clipboard text written and verified"
                );
                return Ok(ClipboardWriteResult {
                    method: (*method).to_string(),
                    verified: true,
                });
            }
            StrategyOutcome::Mismatch(detail) => {
                warn!(
                    trace_id = %trace_id,
                    os = std::env::consts::OS,
                    method = %method,
                    text_len = text_len,
                    detail = %detail,
                    "Clipboard write completed but read-back verification did not match"
                );
                attempts.push(format!("{method}: mismatch ({detail})"));
            }
            StrategyOutcome::Failed(detail) => {
                warn!(
                    trace_id = %trace_id,
                    os = std::env::consts::OS,
                    method = %method,
                    text_len = text_len,
                    detail = %detail,
                    "Clipboard write strategy failed"
                );
                attempts.push(format!("{method}: failed ({detail})"));
            }
        }
    }

    error!(
        trace_id = %trace_id,
        os = std::env::consts::OS,
        text_len = text_len,
        attempts = %attempts.join("; "),
        "All clipboard write strategies failed verification"
    );

    Err(AppError::system(
        "Failed to copy text to the system clipboard. Please retry or check clipboard permissions.",
        trace_id,
    ))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn write_stdin_command_with_timeout(
    program: &str,
    args: &[&str],
    input: &[u8],
    env_vars: &[(&str, &str)],
    timeout: Duration,
) -> Result<(), String> {
    let mut cmd = new_background_command(program);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (key, value) in env_vars {
        cmd.env(key, value);
    }

    let mut child = cmd
        .spawn()
        .map_err(|err| format!("failed to spawn {program}: {err}"))?;

    let stdin_pipe = match child.stdin.take() {
        Some(stdin) => stdin,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("failed to capture stdin for {program}"));
        }
    };

    let payload = input.to_vec();
    let program_name = program.to_string();
    let writer_handle = std::thread::spawn(move || -> Result<(), String> {
        let mut stdin = stdin_pipe;
        stdin
            .write_all(&payload)
            .map_err(|err| format!("failed to write stdin to {program_name}: {err}"))
    });

    let start = Instant::now();
    let mut poll_interval = Duration::from_millis(2);
    let max_poll_interval = Duration::from_millis(25);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let write_res = writer_handle
                    .join()
                    .unwrap_or_else(|_| Err(format!("stdin writer panicked for {program}")));
                if !status.success() {
                    return Err(format!("{program} exited with status {status}"));
                }
                return write_res;
            }
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = writer_handle.join();
                    return Err(format!("{program} timed out"));
                }
                std::thread::sleep(poll_interval);
                poll_interval = (poll_interval * 2).min(max_poll_interval);
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = writer_handle.join();
                return Err(format!("failed to poll {program}: {err}"));
            }
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn read_stdout_command_with_timeout(
    program: &str,
    args: &[&str],
    env_vars: &[(&str, &str)],
    timeout: Duration,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let mut cmd = new_background_command(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (key, value) in env_vars {
        cmd.env(key, value);
    }

    let mut child = cmd
        .spawn()
        .map_err(|err| format!("failed to spawn {program}: {err}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| format!("failed to capture stdout for {program}"))?;

    let reader_handle = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => {
                    if buffer.len() < max_bytes {
                        let take = (max_bytes - buffer.len()).min(count);
                        buffer.extend_from_slice(&chunk[..take]);
                    }
                }
                Err(_) => break,
            }
        }
        buffer
    });

    let start = Instant::now();
    let mut poll_interval = Duration::from_millis(2);
    let max_poll_interval = Duration::from_millis(25);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader_handle.join();
                    return Err(format!("{program} timed out"));
                }
                std::thread::sleep(poll_interval);
                poll_interval = (poll_interval * 2).min(max_poll_interval);
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader_handle.join();
                return Err(format!("failed to poll {program}: {err}"));
            }
        }
    };

    let bytes = reader_handle.join().unwrap_or_default();
    if status.success() {
        Ok(bytes)
    } else {
        Err(format!("{program} exited with status {status}"))
    }
}

#[cfg(target_os = "macos")]
fn run_pbcopy_verified(text: &str) -> StrategyOutcome {
    // GUI apps launched by macOS LaunchServices often lack LC_CTYPE, causing pbcopy/pbpaste
    // to treat input as MacRoman instead of UTF-8. Force UTF-8 explicitly.
    let utf8_env = [("LC_CTYPE", "UTF-8")];
    if let Err(err) = write_stdin_command_with_timeout(
        "/usr/bin/pbcopy",
        &[],
        text.as_bytes(),
        &utf8_env,
        CLIPBOARD_CMD_TIMEOUT,
    ) {
        return StrategyOutcome::Failed(err);
    }

    match read_stdout_command_with_timeout(
        "/usr/bin/pbpaste",
        &[],
        &utf8_env,
        CLIPBOARD_CMD_TIMEOUT,
        MAX_CLIPBOARD_TEXT_BYTES + 1024,
    ) {
        Ok(bytes) => {
            let actual = String::from_utf8_lossy(&bytes);
            if clipboard_text_matches(text, &actual) {
                StrategyOutcome::Verified
            } else {
                StrategyOutcome::Mismatch(format!(
                    "expected {} bytes, pbpaste returned {} bytes",
                    text.len(),
                    actual.len()
                ))
            }
        }
        Err(err) => StrategyOutcome::Failed(err),
    }
}

#[cfg(target_os = "macos")]
fn write_clipboard_macos<R: Runtime>(
    app: &AppHandle<R>,
    text: &str,
    trace_id: &str,
) -> Result<ClipboardWriteResult, AppError> {
    let app_handle = app.clone();
    let text_owned = text.to_string();
    let mut plugin_strategy = move || -> StrategyOutcome {
        let (tx, rx) = std::sync::mpsc::sync_channel::<StrategyOutcome>(1);
        let app_for_main = app_handle.clone();
        let text_for_main = text_owned.clone();

        let dispatch_res = app_handle.run_on_main_thread(move || {
            let outcome = match app_for_main.clipboard().write_text(text_for_main.clone()) {
                Ok(()) => match app_for_main.clipboard().read_text() {
                    Ok(actual) if clipboard_text_matches(&text_for_main, &actual) => {
                        StrategyOutcome::Verified
                    }
                    Ok(actual) => StrategyOutcome::Mismatch(format!(
                        "expected {} bytes, plugin read_text returned {} bytes",
                        text_for_main.len(),
                        actual.len()
                    )),
                    Err(err) => StrategyOutcome::Failed(format!(
                        "plugin read_text verification failed: {err}"
                    )),
                },
                Err(err) => StrategyOutcome::Failed(format!("plugin write_text failed: {err}")),
            };
            let _ = tx.send(outcome);
        });

        if let Err(err) = dispatch_res {
            return StrategyOutcome::Failed(format!("failed to dispatch to main thread: {err}"));
        }

        match rx.recv_timeout(CLIPBOARD_CMD_TIMEOUT) {
            Ok(outcome) => outcome,
            Err(err) => {
                StrategyOutcome::Failed(format!("main-thread clipboard wait failed: {err}"))
            }
        }
    };

    let pbcopy_text = text.to_string();
    let mut pbcopy_strategy = move || run_pbcopy_verified(&pbcopy_text);

    let mut strategies: [(&str, &mut dyn FnMut() -> StrategyOutcome); 2] = [
        ("tauri_plugin_main_thread", &mut plugin_strategy),
        ("macos_pbcopy", &mut pbcopy_strategy),
    ];

    run_clipboard_strategies(text.len(), &mut strategies, trace_id)
}

#[cfg(target_os = "windows")]
fn write_clipboard_windows<R: Runtime>(
    app: &AppHandle<R>,
    text: &str,
    trace_id: &str,
) -> Result<ClipboardWriteResult, AppError> {
    let app_handle = app.clone();
    let text_owned = text.to_string();
    let mut plugin_retry_strategy = move || -> StrategyOutcome {
        let mut last_outcome = StrategyOutcome::Failed("no attempts executed".to_string());
        for attempt in 0..5 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(40 * attempt as u64));
            }
            last_outcome = match app_handle.clipboard().write_text(text_owned.clone()) {
                Ok(()) => match app_handle.clipboard().read_text() {
                    Ok(actual) if clipboard_text_matches(&text_owned, &actual) => {
                        return StrategyOutcome::Verified;
                    }
                    Ok(actual) => StrategyOutcome::Mismatch(format!(
                        "attempt {}: expected {} bytes, read_text returned {} bytes",
                        attempt + 1,
                        text_owned.len(),
                        actual.len()
                    )),
                    Err(err) => StrategyOutcome::Failed(format!(
                        "attempt {}: read_text verification failed: {err}",
                        attempt + 1
                    )),
                },
                Err(err) => StrategyOutcome::Failed(format!(
                    "attempt {}: write_text failed: {err}",
                    attempt + 1
                )),
            };
        }
        last_outcome
    };

    let mut strategies: [(&str, &mut dyn FnMut() -> StrategyOutcome); 1] =
        [("tauri_plugin_retry", &mut plugin_retry_strategy)];

    run_clipboard_strategies(text.len(), &mut strategies, trace_id)
}

#[cfg(target_os = "linux")]
fn run_linux_cli_verified(
    write_program: &str,
    write_args: &[&str],
    read_program: &str,
    read_args: &[&str],
    text: &str,
) -> StrategyOutcome {
    if let Err(err) = write_stdin_command_with_timeout(
        write_program,
        write_args,
        text.as_bytes(),
        &[],
        CLIPBOARD_CMD_TIMEOUT,
    ) {
        return StrategyOutcome::Failed(err);
    }

    match read_stdout_command_with_timeout(
        read_program,
        read_args,
        &[],
        CLIPBOARD_CMD_TIMEOUT,
        MAX_CLIPBOARD_TEXT_BYTES + 1024,
    ) {
        Ok(bytes) => {
            let actual = String::from_utf8_lossy(&bytes);
            if clipboard_text_matches(text, &actual) {
                StrategyOutcome::Verified
            } else {
                StrategyOutcome::Mismatch(format!(
                    "expected {} bytes, {read_program} returned {} bytes",
                    text.len(),
                    actual.len()
                ))
            }
        }
        Err(err) => StrategyOutcome::Failed(err),
    }
}

#[cfg(target_os = "linux")]
fn write_clipboard_linux_gtk<R: Runtime>(app: &AppHandle<R>, text: &str) -> StrategyOutcome {
    let (tx, rx) = std::sync::mpsc::sync_channel::<StrategyOutcome>(1);
    let text_owned = text.to_string();

    let dispatch_res = app.run_on_main_thread(move || {
        if !gtk::is_initialized_main_thread() {
            let _ = tx.send(StrategyOutcome::Failed(
                "GTK is not initialized on the main thread".to_string(),
            ));
            return;
        }
        let Some(display) = gdk::Display::default() else {
            let _ = tx.send(StrategyOutcome::Failed(
                "GTK default display is unavailable".to_string(),
            ));
            return;
        };

        let clipboard = gtk::Clipboard::for_display(&display, &gdk::SELECTION_CLIPBOARD);
        clipboard.set_text(&text_owned);
        clipboard.store();
        display.sync();

        let display_name = display.name();
        let outcome = match clipboard.wait_for_text() {
            Some(actual) if clipboard_text_matches(&text_owned, actual.as_str()) => {
                info!(
                    display = %display_name,
                    wayland = std::env::var_os("WAYLAND_DISPLAY").is_some(),
                    text_len = text_owned.len(),
                    "GTK clipboard selection stored and verified"
                );
                StrategyOutcome::Verified
            }
            Some(actual) => StrategyOutcome::Mismatch(format!(
                "display {display_name}: expected {} bytes, gtk wait_for_text returned {} bytes",
                text_owned.len(),
                actual.len()
            )),
            None => StrategyOutcome::Mismatch(format!(
                "display {display_name}: gtk wait_for_text returned empty clipboard"
            )),
        };
        let _ = tx.send(outcome);
    });

    if let Err(err) = dispatch_res {
        return StrategyOutcome::Failed(format!(
            "failed to dispatch GTK clipboard to main thread: {err}"
        ));
    }

    match rx.recv_timeout(CLIPBOARD_CMD_TIMEOUT) {
        Ok(outcome) => outcome,
        Err(err) => {
            StrategyOutcome::Failed(format!("GTK main-thread clipboard wait failed: {err}"))
        }
    }
}

#[cfg(target_os = "linux")]
fn write_clipboard_linux<R: Runtime>(
    app: &AppHandle<R>,
    text: &str,
    trace_id: &str,
) -> Result<ClipboardWriteResult, AppError> {
    // Primary strategy on Linux: use GTK3's native GtkClipboard on the GTK main thread.
    // On GNOME/Mutter Wayland, compositors intentionally omit wlr-data-control / ext-data-control,
    // causing arboard to fall back to a hidden unfocused XWayland window whose X11 selection is
    // not bridged to native Wayland apps. GTK3 writes through the focused window's native
    // wl_data_device seat serial on Wayland and native CLIPBOARD selection on X11.
    let gtk_app = app.clone();
    let gtk_text = text.to_string();
    let mut gtk_strategy = move || write_clipboard_linux_gtk(&gtk_app, &gtk_text);

    let wl_text = text.to_string();
    let mut wl_copy_strategy = move || {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return StrategyOutcome::Failed("WAYLAND_DISPLAY not set".to_string());
        }
        run_linux_cli_verified("wl-copy", &[], "wl-paste", &["--no-newline"], &wl_text)
    };

    // Keep arboard (tauri_plugin) off the UI main thread to avoid X11 self-read deadlocks.
    let app_handle = app.clone();
    let plugin_text = text.to_string();
    let mut plugin_strategy = move || match app_handle.clipboard().write_text(plugin_text.clone()) {
        Ok(()) => match app_handle.clipboard().read_text() {
            Ok(actual) if clipboard_text_matches(&plugin_text, &actual) => {
                StrategyOutcome::Verified
            }
            Ok(actual) => StrategyOutcome::Mismatch(format!(
                "expected {} bytes, plugin read_text returned {} bytes",
                plugin_text.len(),
                actual.len()
            )),
            Err(err) => {
                StrategyOutcome::Failed(format!("plugin read_text verification failed: {err}"))
            }
        },
        Err(err) => StrategyOutcome::Failed(format!("plugin write_text failed: {err}")),
    };

    let xclip_text = text.to_string();
    let mut xclip_strategy = move || {
        run_linux_cli_verified(
            "xclip",
            &["-selection", "clipboard"],
            "xclip",
            &["-selection", "clipboard", "-o"],
            &xclip_text,
        )
    };

    let xsel_text = text.to_string();
    let mut xsel_strategy = move || {
        run_linux_cli_verified(
            "xsel",
            &["--clipboard", "--input"],
            "xsel",
            &["--clipboard", "--output"],
            &xsel_text,
        )
    };

    let mut strategies: [(&str, &mut dyn FnMut() -> StrategyOutcome); 5] = [
        ("gtk_clipboard_main_thread", &mut gtk_strategy),
        ("linux_wl_copy", &mut wl_copy_strategy),
        ("tauri_plugin", &mut plugin_strategy),
        ("linux_xclip", &mut xclip_strategy),
        ("linux_xsel", &mut xsel_strategy),
    ];

    run_clipboard_strategies(text.len(), &mut strategies, trace_id)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn write_clipboard_fallback<R: Runtime>(
    app: &AppHandle<R>,
    text: &str,
    trace_id: &str,
) -> Result<ClipboardWriteResult, AppError> {
    let app_handle = app.clone();
    let text_owned = text.to_string();
    let mut plugin_strategy = move || match app_handle.clipboard().write_text(text_owned.clone()) {
        Ok(()) => match app_handle.clipboard().read_text() {
            Ok(actual) if clipboard_text_matches(&text_owned, &actual) => StrategyOutcome::Verified,
            Ok(actual) => StrategyOutcome::Mismatch(format!(
                "expected {} bytes, read_text returned {} bytes",
                text_owned.len(),
                actual.len()
            )),
            Err(err) => StrategyOutcome::Failed(format!("read_text failed: {err}")),
        },
        Err(err) => StrategyOutcome::Failed(format!("write_text failed: {err}")),
    };

    let mut strategies: [(&str, &mut dyn FnMut() -> StrategyOutcome); 1] =
        [("tauri_plugin", &mut plugin_strategy)];

    run_clipboard_strategies(text.len(), &mut strategies, trace_id)
}

pub fn write_text_verified<R: Runtime>(
    app: &AppHandle<R>,
    text: &str,
    trace_id: &str,
) -> Result<ClipboardWriteResult, AppError> {
    let validated = validate_clipboard_text(text, trace_id)?;

    #[cfg(target_os = "macos")]
    {
        write_clipboard_macos(app, validated, trace_id)
    }

    #[cfg(target_os = "windows")]
    {
        write_clipboard_windows(app, validated, trace_id)
    }

    #[cfg(target_os = "linux")]
    {
        write_clipboard_linux(app, validated, trace_id)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        write_clipboard_fallback(app, validated, trace_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_clipboard_text_rejects_empty_and_whitespace() {
        let err_empty = validate_clipboard_text("", "trace-1").expect_err("empty should fail");
        assert_eq!(err_empty.code, "ERR_VALIDATION");
        assert_eq!(err_empty.trace_id, "trace-1");

        let err_ws =
            validate_clipboard_text("   \n\t  ", "trace-2").expect_err("whitespace should fail");
        assert_eq!(err_ws.code, "ERR_VALIDATION");
    }

    #[test]
    fn validate_clipboard_text_accepts_normal_text_and_rejects_oversized() {
        assert_eq!(
            validate_clipboard_text("Pixel 10 Pro Fold", "trace-ok").expect("valid"),
            "Pixel 10 Pro Fold"
        );
        let huge = "a".repeat(MAX_CLIPBOARD_TEXT_BYTES + 1);
        let err = validate_clipboard_text(&huge, "trace-big").expect_err("oversized should fail");
        assert_eq!(err.code, "ERR_VALIDATION");
    }

    #[test]
    fn clipboard_text_matches_normalizes_crlf() {
        assert!(clipboard_text_matches("line1\nline2", "line1\nline2"));
        assert!(clipboard_text_matches("line1\nline2", "line1\r\nline2"));
        assert!(clipboard_text_matches("line1\r\nline2", "line1\nline2"));
        assert!(!clipboard_text_matches("line1\nline2", "line1\nline3"));
        assert!(!clipboard_text_matches("abc", ""));
    }

    #[test]
    fn run_clipboard_strategies_falls_back_on_mismatch_and_failure() {
        let mut first_called = false;
        let mut second_called = false;
        let mut third_called = false;

        let mut s1 = || {
            first_called = true;
            StrategyOutcome::Mismatch("clipboard stayed empty".to_string())
        };
        let mut s2 = || {
            second_called = true;
            StrategyOutcome::Failed("busy".to_string())
        };
        let mut s3 = || {
            third_called = true;
            StrategyOutcome::Verified
        };

        let mut strategies: [(&str, &mut dyn FnMut() -> StrategyOutcome); 3] = [
            ("primary", &mut s1),
            ("secondary", &mut s2),
            ("fallback", &mut s3),
        ];

        let result = run_clipboard_strategies(12, &mut strategies, "trace-fallback")
            .expect("fallback strategy should succeed");
        assert!(first_called);
        assert!(second_called);
        assert!(third_called);
        assert_eq!(result.method, "fallback");
        assert!(result.verified);
    }

    #[test]
    fn run_clipboard_strategies_errors_when_all_fail_or_mismatch() {
        let mut s1 = || StrategyOutcome::Mismatch("empty".to_string());
        let mut s2 = || StrategyOutcome::Failed("unavailable".to_string());

        let mut strategies: [(&str, &mut dyn FnMut() -> StrategyOutcome); 2] =
            [("primary", &mut s1), ("fallback", &mut s2)];

        let err = run_clipboard_strategies(20, &mut strategies, "trace-fail")
            .expect_err("all failed should error");
        assert_eq!(err.code, "ERR_SYSTEM");
        assert_eq!(err.trace_id, "trace-fail");
        assert!(err.error.contains("system clipboard"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_pbcopy_verified_roundtrips_utf8_text() {
        let prev = read_stdout_command_with_timeout(
            "/usr/bin/pbpaste",
            &[],
            &[("LC_CTYPE", "UTF-8")],
            CLIPBOARD_CMD_TIMEOUT,
            MAX_CLIPBOARD_TEXT_BYTES,
        )
        .ok();

        let sample = "- **Model:** Pixel 10 Pro Fold\n- **Serial:** 4C291FDCG0007C\n- **Note:** UTF-8 check \u{2713}";
        let outcome = run_pbcopy_verified(sample);
        assert_eq!(outcome, StrategyOutcome::Verified);

        if let Some(prev_bytes) = prev {
            let _ = write_stdin_command_with_timeout(
                "/usr/bin/pbcopy",
                &[],
                &prev_bytes,
                &[("LC_CTYPE", "UTF-8")],
                CLIPBOARD_CMD_TIMEOUT,
            );
        }
    }
}
