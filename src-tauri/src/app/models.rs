use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::app::adb::screen_record::ScreenRecordBackend;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DevicePlatform {
    Android,
    Ios,
}

fn default_device_platform() -> DevicePlatform {
    DevicePlatform::Android
}

impl Default for DevicePlatform {
    fn default() -> Self {
        default_device_platform()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct DeviceCapabilities {
    #[serde(default)]
    pub logs: bool,
    #[serde(default)]
    pub crash_reports: bool,
    #[serde(default)]
    pub shell: bool,
    #[serde(default)]
    pub files: bool,
    #[serde(default)]
    pub install_app: bool,
    #[serde(default)]
    pub screenshot: bool,
    #[serde(default)]
    pub screen_record: bool,
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub reboot: bool,
    #[serde(default)]
    pub connectivity: bool,
    #[serde(default)]
    pub configuration_profiles: bool,
}

impl DeviceCapabilities {
    pub fn android_default() -> Self {
        Self {
            logs: true,
            crash_reports: false,
            shell: true,
            files: true,
            install_app: true,
            screenshot: true,
            screen_record: true,
            mirror: true,
            reboot: true,
            connectivity: true,
            configuration_profiles: false,
        }
    }

    pub fn ios_observation(logs: bool, crash_reports: bool, configuration_profiles: bool) -> Self {
        Self {
            logs,
            crash_reports,
            shell: false,
            files: false,
            install_app: false,
            screenshot: false,
            screen_record: false,
            mirror: false,
            reboot: false,
            connectivity: false,
            configuration_profiles,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceSummary {
    #[serde(default = "default_device_platform")]
    pub platform: DevicePlatform,
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
    pub product: Option<String>,
    pub device: Option<String>,
    pub transport_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceDetail {
    pub serial: String,
    pub os_version: Option<String>,
    pub device_name: Option<String>,
    pub product_type: Option<String>,
    pub connection_type: Option<String>,
    pub trust_status: Option<String>,
    pub name: Option<String>,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub device: Option<String>,
    pub serial_number: Option<String>,
    pub android_version: Option<String>,
    pub api_level: Option<String>,
    pub battery_level: Option<u8>,
    pub wifi_is_on: Option<bool>,
    pub bt_is_on: Option<bool>,
    pub gms_version: Option<String>,
    pub build_fingerprint: Option<String>,
    pub processor: Option<String>,
    pub resolution: Option<String>,
    pub storage_total_bytes: Option<u64>,
    pub memory_total_bytes: Option<u64>,
    pub audio_state: Option<String>,
    pub bluetooth_manager_state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceInfo {
    pub summary: DeviceSummary,
    pub detail: Option<DeviceDetail>,
    #[serde(default)]
    pub capabilities: DeviceCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: Option<u64>,
    pub modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandResult {
    pub serial: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostCommandResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdbInfo {
    pub available: bool,
    pub version_output: String,
    pub command_path: String,
    pub error: Option<String>,
    pub issue_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IosToolStatus {
    pub available: bool,
    pub command_path: String,
    pub version_output: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IosToolsInfo {
    pub devicectl: IosToolStatus,
    pub idevice_id: IosToolStatus,
    pub ideviceinfo: IosToolStatus,
    pub idevicesyslog: IosToolStatus,
    pub idevicecrashreport: IosToolStatus,
    pub idevicescreenshot: IosToolStatus,
    pub cfgutil: IosToolStatus,
    pub usbmuxd: IosToolStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MobileconfigSummary {
    pub display_name: Option<String>,
    pub identifier: Option<String>,
    pub uuid: Option<String>,
    pub payload_type: Option<String>,
    pub payload_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IosProfileInstallStatus {
    Installed,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IosProfileInstallResult {
    pub serial: String,
    pub status: IosProfileInstallStatus,
    pub message: String,
    pub trace_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiHierarchyCaptureResult {
    pub html: String,
    pub xml: String,
    pub screenshot_data_url: Option<String>,
    pub screenshot_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiHierarchyExportResult {
    pub serial: String,
    pub bundle_dir: String,
    pub xml_path: String,
    pub html_path: String,
    pub screenshot_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LogcatExportResult {
    pub serial: String,
    pub output_path: String,
    pub line_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LogcatStatus {
    pub serial: String,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenRecordStatus {
    pub serial: String,
    pub running: bool,
    pub backend: ScreenRecordBackend,
    pub display_path: String,
    pub segment_count: usize,
    #[serde(default)]
    pub artifact_dir: Option<String>,
    #[serde(default)]
    pub logcat_output_path: Option<String>,
    #[serde(default)]
    pub logcat_running: bool,
    #[serde(default)]
    pub logcat_error: Option<String>,
    #[serde(default)]
    pub artifact_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenRecordStartResult {
    pub serial: String,
    pub backend: ScreenRecordBackend,
    pub display_path: String,
    #[serde(default)]
    pub artifact_dir: Option<String>,
    #[serde(default)]
    pub logcat_output_path: Option<String>,
    #[serde(default)]
    pub logcat_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenRecordStopResult {
    pub serial: String,
    pub backend: ScreenRecordBackend,
    pub output_path: String,
    #[serde(default)]
    pub output_paths: Vec<String>,
    pub segment_count: usize,
    #[serde(default)]
    pub artifact_dir: Option<String>,
    #[serde(default)]
    pub logcat_output_path: Option<String>,
    #[serde(default)]
    pub logcat_error: Option<String>,
    #[serde(default)]
    pub artifact_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LegacyLogcatPreset {
    pub name: String,
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PerfSnapshot {
    pub ts_ms: i64,
    pub cpu_total_percent_x100: Option<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cpu_cores_percent_x100: Vec<Option<u16>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cpu_cores_freq_khz: Vec<Option<u32>>,
    pub mem_total_bytes: Option<u64>,
    pub mem_used_bytes: Option<u64>,
    pub net_rx_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
    pub battery_level: Option<u8>,
    pub battery_temp_decic: Option<i32>,
    pub display_refresh_hz_x100: Option<u16>,
    pub missed_frames_per_sec_x100: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetUsageRow {
    pub uid: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<String>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_bps: Option<u64>,
    pub tx_bps: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetProfilerSnapshot {
    pub ts_ms: i64,
    pub dt_ms: Option<u64>,
    #[serde(default)]
    pub rows: Vec<NetUsageRow>,
    pub unsupported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandResponse<T> {
    pub trace_id: String,
    pub data: T,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TerminalSessionInfo {
    pub serial: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TerminalEvent {
    pub serial: String,
    pub session_id: String,
    pub event: String,
    pub stream: Option<String>,
    pub chunk: Option<String>,
    pub exit_code: Option<i32>,
    pub trace_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppInfo {
    pub package_name: String,
    pub version_name: Option<String>,
    pub version_code: Option<String>,
    pub is_system: bool,
    pub apk_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppBasicInfo {
    pub package_name: String,
    pub version_name: Option<String>,
    pub version_code: Option<String>,
    pub first_install_time: Option<String>,
    pub last_update_time: Option<String>,
    pub installer_package_name: Option<String>,
    pub installing_package_name: Option<String>,
    pub originating_package_name: Option<String>,
    pub initiating_package_name: Option<String>,
    pub uid: Option<i64>,
    pub data_dir: Option<String>,
    pub target_sdk: Option<i64>,
    #[serde(default)]
    pub requested_permissions: Vec<String>,
    #[serde(default)]
    pub granted_permissions: Vec<String>,
    pub components_summary: Option<AppComponentsSummary>,
    #[serde(default)]
    pub apk_paths: Vec<String>,
    pub apk_size_bytes_total: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppComponentsSummary {
    pub activities: usize,
    pub services: usize,
    pub receivers: usize,
    pub providers: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppIcon {
    pub package_name: String,
    pub mime_type: String,
    pub data_url: String,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportResult {
    pub serial: String,
    pub success: bool,
    pub output_path: Option<String>,
    pub error: Option<String>,
    pub stream_supported: bool,
    pub progress: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportLogSummary {
    pub report_id: String,
    pub source_path: String,
    pub db_path: String,
    pub total_rows: usize,
    pub min_ts: Option<String>,
    pub max_ts: Option<String>,
    pub levels: HashMap<String, usize>,
    pub buffers: HashMap<String, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct BugreportLogFilters {
    pub levels: Vec<String>,
    pub buffer: Option<String>,
    pub tag: Option<String>,
    pub pid: Option<i64>,
    /// Deprecated: legacy single text filter.
    pub text: Option<String>,
    #[serde(default)]
    pub text_terms: Vec<String>,
    #[serde(default)]
    pub text_excludes: Vec<String>,
    #[serde(default)]
    pub regex_terms: Vec<String>,
    #[serde(default)]
    pub regex_excludes: Vec<String>,
    pub start_ts: Option<String>,
    pub end_ts: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportLogRow {
    pub id: i64,
    pub ts: String,
    pub level: String,
    pub tag: String,
    pub buffer: String,
    pub pid: i64,
    pub tid: i64,
    pub msg: String,
    pub raw_line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportLogPage {
    pub rows: Vec<BugreportLogRow>,
    pub has_more: bool,
    pub next_offset: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportLogMatch {
    pub id: i64,
    pub ts: String,
    pub level: String,
    pub tag: String,
    pub buffer: String,
    pub pid: i64,
    pub tid: i64,
    pub msg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportLogSearchResult {
    pub matches: Vec<BugreportLogMatch>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportLogAroundPage {
    pub rows: Vec<BugreportLogRow>,
    pub anchor_id: i64,
    pub has_before: bool,
    pub has_after: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BugreportExtractTemplateKind {
    Service,
    App,
    Keyword,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportExtractIndexSummary {
    pub report_id: String,
    pub source_path: String,
    pub db_path: String,
    pub total_sections: usize,
    pub total_lines: usize,
    pub service_sections: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportExtractQuery {
    pub kind: BugreportExtractTemplateKind,
    pub input: String,
    pub limit: Option<usize>,
    #[serde(default)]
    pub include_regex: Vec<String>,
    #[serde(default)]
    pub exclude_regex: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportExtractMatch {
    pub section_name: String,
    pub line_start: usize,
    pub line_end: usize,
    pub snippet: String,
    pub hit_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BugreportExtractResult {
    pub report_id: String,
    pub kind: BugreportExtractTemplateKind,
    pub input: String,
    #[serde(default)]
    pub matches: Vec<BugreportExtractMatch>,
    #[serde(default)]
    pub suggestions: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FilePreview {
    pub local_path: String,
    pub mime_type: String,
    pub is_text: bool,
    pub preview_text: Option<String>,
    pub preview_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScrcpyInfo {
    pub available: bool,
    pub version_output: String,
    pub major_version: i32,
    pub command_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardWriteResult {
    pub method: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FrontendErrorRecord {
    pub id: String,
    pub title: String,
    pub source: String,
    pub message: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub trace_id: Option<String>,
    #[serde(default)]
    pub serial: Option<String>,
    #[serde(default)]
    pub route: Option<String>,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ApkInstallErrorCode {
    Success,
    InstallFailedAlreadyExists,
    InstallFailedUpdateIncompatible,
    InstallFailedDuplicatePackage,
    InstallFailedOlderSdk,
    InstallFailedNewerSdk,
    InstallFailedVersionDowngrade,
    InstallFailedInsufficientStorage,
    InstallFailedMediaUnavailable,
    InstallFailedUserRestricted,
    InstallFailedVerificationFailure,
    InstallParseFailedNotApk,
    InstallParseFailedBadManifest,
    InstallParseFailedNoCertificates,
    InstallParseFailedInconsistentCertificates,
    InstallFailedInvalidApk,
    InstallFailedAborted,
    InstallFailedNoMatchingAbis,
    InstallFailedTestOnly,
    UnknownError,
}

impl ApkInstallErrorCode {
    pub fn code(&self) -> &'static str {
        match self {
            ApkInstallErrorCode::Success => "SUCCESS",
            ApkInstallErrorCode::InstallFailedAlreadyExists => "INSTALL_FAILED_ALREADY_EXISTS",
            ApkInstallErrorCode::InstallFailedUpdateIncompatible => {
                "INSTALL_FAILED_UPDATE_INCOMPATIBLE"
            }
            ApkInstallErrorCode::InstallFailedDuplicatePackage => {
                "INSTALL_FAILED_DUPLICATE_PACKAGE"
            }
            ApkInstallErrorCode::InstallFailedOlderSdk => "INSTALL_FAILED_OLDER_SDK",
            ApkInstallErrorCode::InstallFailedNewerSdk => "INSTALL_FAILED_NEWER_SDK",
            ApkInstallErrorCode::InstallFailedVersionDowngrade => {
                "INSTALL_FAILED_VERSION_DOWNGRADE"
            }
            ApkInstallErrorCode::InstallFailedInsufficientStorage => {
                "INSTALL_FAILED_INSUFFICIENT_STORAGE"
            }
            ApkInstallErrorCode::InstallFailedMediaUnavailable => {
                "INSTALL_FAILED_MEDIA_UNAVAILABLE"
            }
            ApkInstallErrorCode::InstallFailedUserRestricted => "INSTALL_FAILED_USER_RESTRICTED",
            ApkInstallErrorCode::InstallFailedVerificationFailure => {
                "INSTALL_FAILED_VERIFICATION_FAILURE"
            }
            ApkInstallErrorCode::InstallParseFailedNotApk => "INSTALL_PARSE_FAILED_NOT_APK",
            ApkInstallErrorCode::InstallParseFailedBadManifest => {
                "INSTALL_PARSE_FAILED_BAD_MANIFEST"
            }
            ApkInstallErrorCode::InstallParseFailedNoCertificates => {
                "INSTALL_PARSE_FAILED_NO_CERTIFICATES"
            }
            ApkInstallErrorCode::InstallParseFailedInconsistentCertificates => {
                "INSTALL_PARSE_FAILED_INCONSISTENT_CERTIFICATES"
            }
            ApkInstallErrorCode::InstallFailedInvalidApk => "INSTALL_FAILED_INVALID_APK",
            ApkInstallErrorCode::InstallFailedAborted => "INSTALL_FAILED_ABORTED",
            ApkInstallErrorCode::InstallFailedNoMatchingAbis => "INSTALL_FAILED_NO_MATCHING_ABIS",
            ApkInstallErrorCode::InstallFailedTestOnly => "INSTALL_FAILED_TEST_ONLY",
            ApkInstallErrorCode::UnknownError => "UNKNOWN_ERROR",
        }
    }

    #[allow(dead_code)]
    pub fn description(&self) -> &'static str {
        match self {
            ApkInstallErrorCode::Success => "Installation successful",
            ApkInstallErrorCode::InstallFailedAlreadyExists => {
                "App already installed with different signature"
            }
            ApkInstallErrorCode::InstallFailedUpdateIncompatible => {
                "Update incompatible with existing installation"
            }
            ApkInstallErrorCode::InstallFailedDuplicatePackage => {
                "Package already exists on device"
            }
            ApkInstallErrorCode::InstallFailedOlderSdk => {
                "Device Android version too old for this APK"
            }
            ApkInstallErrorCode::InstallFailedNewerSdk => "APK requires older Android version",
            ApkInstallErrorCode::InstallFailedVersionDowngrade => {
                "Cannot downgrade - use -d flag or uninstall first"
            }
            ApkInstallErrorCode::InstallFailedInsufficientStorage => {
                "Not enough storage space on device"
            }
            ApkInstallErrorCode::InstallFailedMediaUnavailable => "Storage media not available",
            ApkInstallErrorCode::InstallFailedUserRestricted => {
                "User restricted from installing apps"
            }
            ApkInstallErrorCode::InstallFailedVerificationFailure => "Package verification failed",
            ApkInstallErrorCode::InstallParseFailedNotApk => "File is not a valid APK",
            ApkInstallErrorCode::InstallParseFailedBadManifest => {
                "Invalid AndroidManifest.xml in APK"
            }
            ApkInstallErrorCode::InstallParseFailedNoCertificates => "APK is not signed",
            ApkInstallErrorCode::InstallParseFailedInconsistentCertificates => {
                "APK signature inconsistent with installed version"
            }
            ApkInstallErrorCode::InstallFailedInvalidApk => "APK file is corrupted or invalid",
            ApkInstallErrorCode::InstallFailedAborted => "Installation was aborted",
            ApkInstallErrorCode::InstallFailedNoMatchingAbis => {
                "APK not compatible with device CPU architecture"
            }
            ApkInstallErrorCode::InstallFailedTestOnly => "Test-only APK - use -t flag to install",
            ApkInstallErrorCode::UnknownError => "Unknown installation error",
        }
    }

    pub fn from_output(output: &str) -> Self {
        if output.trim().is_empty() {
            return ApkInstallErrorCode::UnknownError;
        }
        let lines: Vec<&str> = output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let has_failure = lines
            .iter()
            .any(|line| line.contains("Failure") || line.starts_with("Error"));
        if !has_failure
            && lines
                .iter()
                .any(|line| line.eq_ignore_ascii_case("success"))
        {
            return ApkInstallErrorCode::Success;
        }
        let upper = output.to_uppercase();
        for code in [
            ApkInstallErrorCode::InstallFailedAlreadyExists,
            ApkInstallErrorCode::InstallFailedUpdateIncompatible,
            ApkInstallErrorCode::InstallFailedDuplicatePackage,
            ApkInstallErrorCode::InstallFailedOlderSdk,
            ApkInstallErrorCode::InstallFailedNewerSdk,
            ApkInstallErrorCode::InstallFailedVersionDowngrade,
            ApkInstallErrorCode::InstallFailedInsufficientStorage,
            ApkInstallErrorCode::InstallFailedMediaUnavailable,
            ApkInstallErrorCode::InstallFailedUserRestricted,
            ApkInstallErrorCode::InstallFailedVerificationFailure,
            ApkInstallErrorCode::InstallParseFailedNotApk,
            ApkInstallErrorCode::InstallParseFailedBadManifest,
            ApkInstallErrorCode::InstallParseFailedNoCertificates,
            ApkInstallErrorCode::InstallParseFailedInconsistentCertificates,
            ApkInstallErrorCode::InstallFailedInvalidApk,
            ApkInstallErrorCode::InstallFailedAborted,
            ApkInstallErrorCode::InstallFailedNoMatchingAbis,
            ApkInstallErrorCode::InstallFailedTestOnly,
        ] {
            if upper.contains(code.code()) {
                return code;
            }
        }
        ApkInstallErrorCode::UnknownError
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ApkInfo {
    pub path: String,
    pub package_name: Option<String>,
    pub version_code: Option<i32>,
    pub version_name: Option<String>,
    pub min_sdk_version: Option<i32>,
    pub target_sdk_version: Option<i32>,
    pub is_split_apk: bool,
    pub split_apk_paths: Vec<String>,
    pub file_size_bytes: u64,
    pub error: Option<String>,
}

impl ApkInfo {
    pub fn is_valid(&self) -> bool {
        self.error.is_none() && self.package_name.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ApkInstallResult {
    pub serial: String,
    pub success: bool,
    pub error_code: ApkInstallErrorCode,
    pub raw_output: String,
    pub duration_seconds: f64,
    pub device_model: Option<String>,
}

impl ApkInstallResult {
    #[allow(dead_code)]
    pub fn error_message(&self) -> String {
        if self.success {
            String::new()
        } else {
            self.error_code.description().to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ApkBatchInstallResult {
    pub apk_path: String,
    pub apk_info: Option<ApkInfo>,
    pub results: HashMap<String, ApkInstallResult>,
    pub total_duration_seconds: f64,
}

impl ApkBatchInstallResult {
    #[allow(dead_code)]
    pub fn successful_count(&self) -> usize {
        self.results.values().filter(|item| item.success).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_apk_error_code() {
        let output = "Failure [INSTALL_FAILED_VERSION_DOWNGRADE]";
        let code = ApkInstallErrorCode::from_output(output);
        assert_eq!(code, ApkInstallErrorCode::InstallFailedVersionDowngrade);
    }

    #[test]
    fn apk_error_code_does_not_misclassify_substring_success_as_success() {
        let output =
            "adb: failed to install /tmp/my_success_build.apk: Failure [INSTALL_FAILED_OLDER_SDK]";
        assert_eq!(
            ApkInstallErrorCode::from_output(output),
            ApkInstallErrorCode::InstallFailedOlderSdk
        );

        let error_with_success_line = "Error: something broke\nSuccess\n";
        assert_eq!(
            ApkInstallErrorCode::from_output(error_with_success_line),
            ApkInstallErrorCode::UnknownError
        );

        let clean_success = "Performing Streamed Install\nSuccess\n";
        assert_eq!(
            ApkInstallErrorCode::from_output(clean_success),
            ApkInstallErrorCode::Success
        );
    }

    #[test]
    fn net_profiler_snapshot_serializes_rows_even_when_empty() {
        let snapshot = NetProfilerSnapshot {
            ts_ms: 0,
            dt_ms: None,
            rows: vec![],
            unsupported: false,
        };
        let value = serde_json::to_value(snapshot).expect("serialize");
        assert!(value.get("rows").is_some());
    }
}
