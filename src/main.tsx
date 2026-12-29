import React from "react";
import ReactDOM from "react-dom/client";
import { HashRouter } from "react-router-dom";
import App from "./App";
import { AppErrorBoundary } from "./AppErrorBoundary";
import { isErrorAlreadyRecorded, recordExternalAppError } from "./errorRecords";

if (typeof window !== "undefined") {
  window.addEventListener("error", (event) => {
    const candidate = event.error ?? event.message;
    if (isErrorAlreadyRecorded(candidate)) {
      return;
    }
    recordExternalAppError({
      title: "Unhandled Window Error",
      source: "frontend.onerror",
      error: candidate,
    });
  });

  window.addEventListener("unhandledrejection", (event) => {
    if (isErrorAlreadyRecorded(event.reason)) {
      return;
    }
    recordExternalAppError({
      title: "Unhandled Promise Rejection",
      source: "frontend.unhandledrejection",
      error: event.reason,
    });
  });
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <AppErrorBoundary>
      <HashRouter>
        <App />
      </HashRouter>
    </AppErrorBoundary>
  </React.StrictMode>,
);
