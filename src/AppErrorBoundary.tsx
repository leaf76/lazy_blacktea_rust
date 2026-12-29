import React, { type ReactNode } from "react";
import { exportDiagnosticsBundle } from "./api";
import { copyTextToClipboard } from "./clipboard";
import { recordExternalAppError, type ErrorRecord } from "./errorRecords";
import { isTauriRuntime } from "./tauriEnv";

type AppErrorBoundaryProps = {
  children: ReactNode;
};

type AppErrorBoundaryState = {
  hasError: boolean;
  errorRecord: ErrorRecord | null;
  statusMessage: string | null;
  exportingDiagnostics: boolean;
};

export class AppErrorBoundary extends React.Component<AppErrorBoundaryProps, AppErrorBoundaryState> {
  state: AppErrorBoundaryState = {
    hasError: false,
    errorRecord: null,
    statusMessage: null,
    exportingDiagnostics: false,
  };

  static getDerivedStateFromError(): Partial<AppErrorBoundaryState> {
    return { hasError: true };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo) {
    const record = recordExternalAppError({
      title: "Application Render Error",
      source: "frontend.render",
      error,
      message: info.componentStack?.trim()
        ? `${error.message}\n${info.componentStack.trim()}`
        : error.message,
    });
    this.setState({ errorRecord: record });
  }

  private handleReload = () => {
    window.location.reload();
  };

  private handleGoHomeAndReload = () => {
    window.location.hash = "#/";
    window.location.reload();
  };

  private handleCopyDetails = async () => {
    const record = this.state.errorRecord;
    const summary = record
      ? [
          `Title: ${record.title}`,
          `Source: ${record.source}`,
          record.trace_id ? `Trace ID: ${record.trace_id}` : null,
          record.route ? `Route: ${record.route}` : null,
          `Message: ${record.message}`,
        ]
          .filter(Boolean)
          .join("\n")
      : "Application render error";

    try {
      await copyTextToClipboard(summary, {
        title: "Copy Render Error Details",
        source: "frontend.render.copy",
      });
      this.setState({ statusMessage: "Error details copied to clipboard." });
    } catch {
      this.setState({ statusMessage: "Failed to copy error details." });
    }
  };

  private handleExportDiagnostics = async () => {
    if (this.state.exportingDiagnostics) {
      return;
    }
    this.setState({ exportingDiagnostics: true, statusMessage: null });
    try {
      const response = await exportDiagnosticsBundle();
      const path = response.data.trim();
      this.setState({
        statusMessage: path ? `Diagnostics exported: ${path}` : "Diagnostics bundle exported.",
      });
    } catch {
      this.setState({ statusMessage: "Unable to export diagnostics bundle." });
    } finally {
      this.setState({ exportingDiagnostics: false });
    }
  };

  render() {
    if (this.state.hasError) {
      const record = this.state.errorRecord;
      return (
        <div className="page-section">
          <section className="panel empty-state">
            <div className="stack">
              <h1>Application error</h1>
              <p className="muted">
                The app hit an unexpected render error. Reload to recover, or export diagnostics for support.
              </p>
              {record && (
                <div className="inline-alert error">
                  <strong>{record.message.split("\n")[0]}</strong>
                  {record.trace_id && <span className="muted">Trace ID: {record.trace_id}</span>}
                </div>
              )}
              {this.state.statusMessage && <p className="muted">{this.state.statusMessage}</p>}
            </div>
            <div className="button-row">
              <button type="button" onClick={this.handleReload}>
                Reload App
              </button>
              <button type="button" className="ghost" onClick={this.handleGoHomeAndReload}>
                Go Home &amp; Reload
              </button>
              <button type="button" className="ghost" onClick={() => void this.handleCopyDetails()}>
                Copy Error Details
              </button>
              {isTauriRuntime() && (
                <button
                  type="button"
                  className="ghost"
                  onClick={() => void this.handleExportDiagnostics()}
                  disabled={this.state.exportingDiagnostics}
                >
                  {this.state.exportingDiagnostics ? "Exporting..." : "Export Diagnostics"}
                </button>
              )}
            </div>
          </section>
        </div>
      );
    }
    return this.props.children;
  }
}
