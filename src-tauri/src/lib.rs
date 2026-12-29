pub mod app;

use app::commands::{
    adb_connect, adb_pair, adb_root_devices, adb_server_control, cancel_apk_install,
    cancel_bugreport, capture_screenshot, capture_ui_hierarchy, check_adb, check_ios_tools,
    check_scrcpy, clear_app_data, clear_logcat, delete_device_path, export_diagnostics_bundle,
    export_discovery_service_dump, export_ios_crash_reports, export_logcat, export_ui_hierarchy,
    force_stop_app, generate_bugreport, get_app_basic_info, get_app_icon, get_config,
    get_ios_syslog_status, get_logcat_status, get_screen_record_status, import_theme_background,
    inspect_apk, install_apk_batch, install_ios_configuration_profile, launch_app, launch_scrcpy,
    list_apps, list_device_files, list_devices, load_legacy_logcat_presets, log_frontend_error,
    mkdir_device_dir, open_app_info, persist_terminal_state, prepare_bugreport_extract_index,
    prepare_bugreport_logcat, preview_local_file, pull_device_dcim_batch, pull_device_file,
    push_device_file, query_bugreport_extract, query_bugreport_logcat,
    query_bugreport_logcat_around, reboot_devices, rename_device_path, reset_config, run_shell,
    save_app_config, search_bugreport_logcat, set_app_enabled, set_bluetooth_state,
    set_logcat_buffer_size, set_net_profiler_pinned_uids, set_wifi_state, start_bluetooth_monitor,
    start_device_tracking, start_ios_syslog, start_logcat, start_net_profiler, start_perf_monitor,
    start_screen_record, start_terminal_session, stop_bluetooth_monitor, stop_device_tracking,
    stop_ios_syslog, stop_logcat, stop_net_profiler, stop_perf_monitor, stop_screen_record,
    stop_terminal_session, uninstall_app, validate_mobileconfig, write_clipboard_text,
    write_terminal_session,
};
use app::logging::init_logging;
use app::state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    app::platform::init_platform_environment();
    init_logging();
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_app_config,
            reset_config,
            import_theme_background,
            check_adb,
            check_ios_tools,
            write_clipboard_text,
            log_frontend_error,
            export_diagnostics_bundle,
            list_devices,
            start_device_tracking,
            stop_device_tracking,
            adb_pair,
            adb_connect,
            adb_server_control,
            adb_root_devices,
            set_logcat_buffer_size,
            pull_device_dcim_batch,
            export_discovery_service_dump,
            run_shell,
            start_terminal_session,
            write_terminal_session,
            stop_terminal_session,
            persist_terminal_state,
            reboot_devices,
            set_wifi_state,
            set_bluetooth_state,
            inspect_apk,
            install_apk_batch,
            cancel_apk_install,
            capture_screenshot,
            start_screen_record,
            stop_screen_record,
            get_screen_record_status,
            list_device_files,
            pull_device_file,
            push_device_file,
            mkdir_device_dir,
            rename_device_path,
            delete_device_path,
            preview_local_file,
            capture_ui_hierarchy,
            export_ui_hierarchy,
            start_perf_monitor,
            stop_perf_monitor,
            start_net_profiler,
            stop_net_profiler,
            set_net_profiler_pinned_uids,
            start_logcat,
            stop_logcat,
            get_logcat_status,
            start_ios_syslog,
            stop_ios_syslog,
            get_ios_syslog_status,
            load_legacy_logcat_presets,
            clear_logcat,
            export_logcat,
            export_ios_crash_reports,
            validate_mobileconfig,
            install_ios_configuration_profile,
            start_bluetooth_monitor,
            stop_bluetooth_monitor,
            list_apps,
            get_app_basic_info,
            get_app_icon,
            uninstall_app,
            force_stop_app,
            clear_app_data,
            set_app_enabled,
            open_app_info,
            launch_app,
            check_scrcpy,
            launch_scrcpy,
            generate_bugreport,
            cancel_bugreport,
            prepare_bugreport_logcat,
            prepare_bugreport_extract_index,
            query_bugreport_logcat,
            query_bugreport_extract,
            search_bugreport_logcat,
            query_bugreport_logcat_around
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            // Kill spawned child processes / monitor threads on exit so they are not orphaned.
            if let tauri::RunEvent::ExitRequested { .. } = event {
                let state = app_handle.state::<AppState>();
                app::commands::shutdown_all(state.inner());
            }
        });
}
