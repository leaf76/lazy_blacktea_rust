import { describe, expect, it, vi } from "vitest";
import { copyTextToClipboard } from "./clipboard";

describe("copyTextToClipboard", () => {
  it("rejects empty or whitespace-only text without calling any backend", async () => {
    const writeViaBackend = vi.fn();
    const recordFailure = vi.fn();

    await expect(
      copyTextToClipboard("   ", { title: "Copy Device Info", source: "devices.copy_info" }, {
        isTauri: () => true,
        writeViaBackend,
        recordFailure,
      }),
    ).rejects.toThrow("Nothing to copy.");

    expect(writeViaBackend).not.toHaveBeenCalled();
    expect(recordFailure).not.toHaveBeenCalled();
  });

  it("returns verified result when backend clipboard succeeds", async () => {
    const writeViaBackend = vi.fn().mockResolvedValue({
      method: "tauri_plugin_main_thread",
      verified: true,
    });
    const writeViaBrowserClipboard = vi.fn();
    const recordFailure = vi.fn();

    const result = await copyTextToClipboard(
      "Pixel 10 Pro Fold",
      { title: "Copy Device Info", source: "devices.copy_info", serial: "4C291FDCG0007C" },
      {
        isTauri: () => true,
        writeViaBackend,
        writeViaBrowserClipboard,
        recordFailure,
      },
    );

    expect(result).toEqual({ method: "tauri_plugin_main_thread", verified: true });
    expect(writeViaBackend).toHaveBeenCalledWith("Pixel 10 Pro Fold");
    expect(writeViaBrowserClipboard).not.toHaveBeenCalled();
    expect(recordFailure).not.toHaveBeenCalled();
  });

  it("falls back to navigator.clipboard and logs warning when backend fails", async () => {
    const writeViaBackend = vi.fn().mockRejectedValue({
      error: "Clipboard verification mismatch",
      code: "ERR_SYSTEM",
      trace_id: "trace-copy-1",
    });
    const writeViaBrowserClipboard = vi.fn().mockResolvedValue(undefined);
    const logWarning = vi.fn();
    const recordFailure = vi.fn();

    const result = await copyTextToClipboard(
      "4C291FDCG0007C",
      { title: "Copy Device Info", source: "devices.copy_info", serial: "4C291FDCG0007C" },
      {
        isTauri: () => true,
        writeViaBackend,
        writeViaBrowserClipboard,
        logWarning,
        recordFailure,
      },
    );

    expect(result).toEqual({ method: "navigator.clipboard", verified: false });
    expect(writeViaBrowserClipboard).toHaveBeenCalledWith("4C291FDCG0007C");
    expect(logWarning).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "Copy Device Info",
        source: "devices.copy_info",
        trace_id: "trace-copy-1",
      }),
    );
    expect(recordFailure).not.toHaveBeenCalled();
  });

  it("falls back to document.execCommand when browser clipboard fails", async () => {
    const writeViaBrowserClipboard = vi.fn().mockRejectedValue(new Error("NotAllowedError"));
    const writeViaExecCommand = vi.fn().mockReturnValue(true);

    const result = await copyTextToClipboard(
      "hello",
      { title: "Copy", source: "test" },
      {
        isTauri: () => false,
        writeViaBrowserClipboard,
        writeViaExecCommand,
      },
    );

    expect(result).toEqual({ method: "document.execCommand", verified: false });
    expect(writeViaExecCommand).toHaveBeenCalledWith("hello");
  });

  it("records a structured error and throws when every strategy fails (never false success)", async () => {
    const writeViaBackend = vi.fn().mockRejectedValue({
      error: "Failed to write text to system clipboard",
      code: "ERR_SYSTEM",
      trace_id: "trace-copy-fail",
    });
    const writeViaBrowserClipboard = vi.fn().mockRejectedValue(new Error("Clipboard denied"));
    const writeViaExecCommand = vi.fn().mockReturnValue(false);
    const logWarning = vi.fn();
    const recordFailure = vi.fn();

    await expect(
      copyTextToClipboard(
        "secret-serial",
        {
          title: "Copy Device Info",
          source: "devices.copy_info",
          serial: "4C291FDCG0007C",
          route: "/devices",
        },
        {
          isTauri: () => true,
          writeViaBackend,
          writeViaBrowserClipboard,
          writeViaExecCommand,
          logWarning,
          recordFailure,
        },
      ),
    ).rejects.toMatchObject({
      code: "ERR_SYSTEM",
      trace_id: "trace-copy-fail",
    });

    expect(recordFailure).toHaveBeenCalledTimes(1);
    expect(recordFailure).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "Copy Device Info",
        source: "devices.copy_info",
        serial: "4C291FDCG0007C",
        route: "/devices",
        code: "ERR_SYSTEM",
        trace_id: "trace-copy-fail",
      }),
    );
  });
});
