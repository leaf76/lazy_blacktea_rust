import { logFrontendError, writeClipboardText } from "./api";
import { normalizeStructuredError, recordExternalAppError } from "./errorRecords";
import { isTauriRuntime } from "./tauriEnv";

export type ClipboardCopyContext = {
  title?: string;
  source?: string;
  serial?: string | null;
  route?: string | null;
};

export type ClipboardCopyResult = {
  method: string;
  verified: boolean;
};

export type ClipboardCopyDeps = {
  isTauri?: () => boolean;
  writeViaBackend?: (text: string) => Promise<{ method: string; verified: boolean }>;
  writeViaBrowserClipboard?: (text: string) => Promise<void>;
  writeViaExecCommand?: (text: string) => boolean;
  logWarning?: (input: {
    title: string;
    source: string;
    message: string;
    serial?: string | null;
    route?: string | null;
    code?: string | null;
    trace_id?: string | null;
  }) => void;
  recordFailure?: (input: {
    title: string;
    source: string;
    error: unknown;
    message?: string | null;
    code?: string | null;
    trace_id?: string | null;
    serial?: string | null;
    route?: string | null;
  }) => void;
};

const defaultWriteViaBrowserClipboard = async (text: string): Promise<void> => {
  if (typeof navigator === "undefined" || !navigator.clipboard?.writeText) {
    throw new Error("Browser clipboard API is unavailable.");
  }
  await navigator.clipboard.writeText(text);
};

const defaultWriteViaExecCommand = (text: string): boolean => {
  if (typeof document === "undefined" || !document.body || typeof document.execCommand !== "function") {
    return false;
  }
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.top = "-9999px";
  textarea.style.left = "-9999px";
  textarea.style.opacity = "0";
  document.body.appendChild(textarea);
  const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  try {
    textarea.focus();
    textarea.select();
    textarea.setSelectionRange(0, text.length);
    return document.execCommand("copy");
  } catch {
    return false;
  } finally {
    document.body.removeChild(textarea);
    if (previousFocus && document.contains(previousFocus)) {
      previousFocus.focus();
    }
  }
};

export const copyTextToClipboard = async (
  text: string,
  context: ClipboardCopyContext = {},
  deps: ClipboardCopyDeps = {},
): Promise<ClipboardCopyResult> => {
  const title = context.title?.trim() || "Copy to Clipboard";
  const source = context.source?.trim() || "clipboard.write";

  if (!text || !text.trim()) {
    throw new Error("Nothing to copy.");
  }

  const inTauri = deps.isTauri ?? isTauriRuntime;
  const writeBackend =
    deps.writeViaBackend ??
    (async (value: string) => {
      const response = await writeClipboardText(value, { recordError: false });
      return response.data;
    });
  const writeBrowser = deps.writeViaBrowserClipboard ?? defaultWriteViaBrowserClipboard;
  const writeExec = deps.writeViaExecCommand ?? defaultWriteViaExecCommand;
  const warn =
    deps.logWarning ??
    ((entry) => {
      void logFrontendError({
        ...entry,
        level: "warn",
      });
    });
  const recordFailure =
    deps.recordFailure ??
    ((entry) => {
      recordExternalAppError(entry);
    });

  const errors: string[] = [];
  let lastError: unknown = null;
  let lastCode: string | null = null;
  let lastTraceId: string | null = null;

  if (inTauri()) {
    try {
      const backendResult = await writeBackend(text);
      if (backendResult.verified) {
        return backendResult;
      }
      const unverifiedMessage = `Backend clipboard write via ${backendResult.method} could not be verified.`;
      errors.push(unverifiedMessage);
      warn({
        title,
        source,
        message: unverifiedMessage,
        serial: context.serial ?? null,
        route: context.route ?? null,
      });
    } catch (error) {
      lastError = error;
      const structured = normalizeStructuredError(error);
      lastCode = structured.code;
      lastTraceId = structured.trace_id;
      errors.push(`backend: ${structured.message}`);
      warn({
        title,
        source,
        message: `Backend clipboard write failed (${structured.message}).`,
        code: structured.code,
        trace_id: structured.trace_id,
        serial: context.serial ?? null,
        route: context.route ?? null,
      });
    }
  } else {
    try {
      await writeBrowser(text);
      return { method: "navigator.clipboard", verified: false };
    } catch (error) {
      lastError = error;
      const structured = normalizeStructuredError(error);
      errors.push(`navigator.clipboard: ${structured.message}`);
    }

    if (writeExec(text)) {
      return { method: "document.execCommand", verified: false };
    }
    errors.push("document.execCommand: returned false");
  }

  const diagnosticMessage = `Failed to copy text to clipboard (${errors.join("; ")}).`;
  recordFailure({
    title,
    source,
    error: lastError ?? new Error(diagnosticMessage),
    message: diagnosticMessage,
    code: lastCode,
    trace_id: lastTraceId,
    serial: context.serial ?? null,
    route: context.route ?? null,
  });

  if (lastCode || lastTraceId) {
    throw {
      error: "Failed to copy text to clipboard. Please retry or check clipboard permissions.",
      code: lastCode ?? "ERR_SYSTEM",
      trace_id: lastTraceId ?? "",
    };
  }
  throw new Error("Failed to copy text to clipboard. Please retry or check clipboard permissions.");
};
