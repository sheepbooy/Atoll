import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

function setTauriRuntime(enabled: boolean) {
  if (enabled) {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    return;
  }

  Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
}

describe("Tauri bridge", () => {
  it("persists layout metrics without issuing a presentation transition", async () => {
    setTauriRuntime(true);
    const { updateIslandLayoutMetrics, setIslandPresentation } = await import("./tauri");
    await updateIslandLayoutMetrics({ expandedWingLeft: 240, expandedWingRight: 300 });
    expect(invoke).toHaveBeenCalledWith("update_island_layout_metrics", { expandedWingLeft: 240, expandedWingRight: 300 });
    await setIslandPresentation({ mode: "expanded", expandedSettings: true });
    expect(invoke).toHaveBeenLastCalledWith("set_island_presentation", expect.objectContaining({
      mode: "expanded", expandedSettings: true, transitionId: expect.any(Number),
    }));
  });
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    setTauriRuntime(false);
  });

  afterEach(() => {
    setTauriRuntime(false);
    window.history.pushState({}, "", "/");
    vi.restoreAllMocks();
  });

  it("invokes set_ime_active in the Tauri runtime", async () => {
    setTauriRuntime(true);
    const { setImeActive } = await import("./tauri");

    await setImeActive(true);
    await setImeActive(false);

    expect(invoke).toHaveBeenNthCalledWith(1, "set_ime_active", { active: true });
    expect(invoke).toHaveBeenNthCalledWith(2, "set_ime_active", { active: false });
  });

  it("starts with an empty browser fallback snapshot", async () => {
    const { EMPTY_HOOK_HEALTH, getSnapshot } = await import("./tauri");

    await expect(getSnapshot()).resolves.toEqual({
      online: true,
      pendingCount: 0,
      archivedCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      dailyTokens: {
        inputTokens: 0,
        outputTokens: 0,
        cacheReadTokens: 0,
        cacheCreationTokens: 0,
      },
      activeSessionTokens: {
        inputTokens: 0,
        outputTokens: 0,
        cacheReadTokens: 0,
        cacheCreationTokens: 0,
      },
      dailyTokensByModel: {},
      activeSessionTokensByModel: {},
      hookHealth: EMPTY_HOOK_HEALTH,
    });
  });

  it("invokes quit_atoll in the Tauri runtime", async () => {
    setTauriRuntime(true);
    const { quitAtoll } = await import("./tauri");

    await quitAtoll();

    expect(invoke).toHaveBeenCalledOnce();
    expect(invoke).toHaveBeenCalledWith("quit_atoll");
  });

  it("detects Tauri runtime after module import", async () => {
    const { quitAtoll } = await import("./tauri");

    setTauriRuntime(true);
    await quitAtoll();

    expect(invoke).toHaveBeenCalledWith("quit_atoll");
  });

  it("returns a copy of browser fallback recent requests", async () => {
    const { getSnapshot } = await import("./tauri");
    const snapshot = await getSnapshot();

    snapshot.recent.push({
      id: "mutated",
      agent: "claude",
      session: "local",
      command: "Bash: test",
      detail: "",
      cwd: "/tmp",
      requestedAt: new Date().toISOString(),
      status: "pending",
    });

    await expect(getSnapshot()).resolves.toMatchObject({ recent: [] });
  });

  it("normalizes snake_case hook health from IPC payloads", async () => {
    setTauriRuntime(true);
    invoke.mockResolvedValueOnce({
      online: true,
      pendingCount: 0,
      archivedCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      dailyTokens: {
        inputTokens: 0,
        outputTokens: 0,
        cacheReadTokens: 0,
        cacheCreationTokens: 0,
      },
      activeSessionTokens: {
        inputTokens: 0,
        outputTokens: 0,
        cacheReadTokens: 0,
        cacheCreationTokens: 0,
      },
      hook_health: {
        claude: {
          installed: true,
          script_found: true,
          settings_path: "/tmp/claude.json",
          script_path: "/tmp/atoll-claude-hook.mjs",
        },
        codex: {
          installed: true,
          script_found: true,
          settings_path: "/tmp/codex.json",
          script_path: "/tmp/atoll-codex-hook.mjs",
        },
      },
    });

    const { getSnapshot } = await import("./tauri");
    const snapshot = await getSnapshot();

    expect(snapshot.hookHealth.claude.scriptFound).toBe(true);
    expect(snapshot.hookHealth.codex.scriptPath).toBe("/tmp/atoll-codex-hook.mjs");
  });

  it("coalesces concurrent snapshot IPC calls", async () => {
    setTauriRuntime(true);
    let resolveInvoke!: (value: unknown) => void;
    invoke.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveInvoke = resolve;
      }),
    );
    const { getSnapshot, EMPTY_HOOK_HEALTH } = await import("./tauri");
    const first = getSnapshot();
    const second = getSnapshot();

    expect(invoke).toHaveBeenCalledTimes(1);
    resolveInvoke({
      online: true,
      pendingCount: 0,
      archivedCount: 0,
      activeRequest: null,
      recent: [],
      sessions: [],
      dailyTokens: { inputTokens: 0, outputTokens: 0, cacheReadTokens: 0, cacheCreationTokens: 0 },
      activeSessionTokens: { inputTokens: 0, outputTokens: 0, cacheReadTokens: 0, cacheCreationTokens: 0 },
      hookHealth: EMPTY_HOOK_HEALTH,
    });

    await expect(Promise.all([first, second])).resolves.toHaveLength(2);
    expect(invoke).toHaveBeenCalledTimes(1);
  });

  it("detects Windows micro island synchronously", async () => {
    setTauriRuntime(true);
    const originalUserAgent = navigator.userAgent;
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
    });

    const { usesMicroIslandSync } = await import("./tauri");
    expect(usesMicroIslandSync()).toBe(true);

    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: originalUserAgent,
    });
  });

  it("reports unavailable autostart outside the Tauri runtime", async () => {
    const { getAutostartStatus, setAutostartEnabled, openLoginItemsSettings } = await import("./tauri");
    await expect(getAutostartStatus()).resolves.toBe("unavailable");
    await setAutostartEnabled(true);
    await openLoginItemsSettings();
    expect(invoke).not.toHaveBeenCalled();
  });

  it("delegates autostart controls and preserves the approval state", async () => {
    setTauriRuntime(true);
    invoke.mockResolvedValueOnce("requiresApproval");
    const { getAutostartStatus, setAutostartEnabled, openLoginItemsSettings } = await import("./tauri");
    await expect(getAutostartStatus()).resolves.toBe("requiresApproval");
    await setAutostartEnabled(true);
    await setAutostartEnabled(false);
    await openLoginItemsSettings();
    expect(invoke).toHaveBeenNthCalledWith(1, "get_autostart_status");
    expect(invoke).toHaveBeenNthCalledWith(2, "set_autostart_enabled", { enabled: true });
    expect(invoke).toHaveBeenNthCalledWith(3, "set_autostart_enabled", { enabled: false });
    expect(invoke).toHaveBeenNthCalledWith(4, "open_login_items_settings");
  });

  it("uses Cursor hook status fallback in demo mode", async () => {
    window.history.pushState({}, "", "/?demo=approval");
    const { getCursorHookStatus } = await import("./tauri");

    await expect(getCursorHookStatus()).resolves.toMatchObject({
      installed: true,
      scriptFound: true,
      settingsPath: "~/.cursor/hooks.json",
    });
  });

  it("only opens http and https URLs", async () => {
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    const { openUrl } = await import("./tauri");

    await openUrl("https://example.com");
    await openUrl("http://example.com");
    await openUrl("file:///tmp/secret");
    await openUrl("javascript:alert(1)");

    expect(open).toHaveBeenCalledTimes(2);
    expect(open).toHaveBeenNthCalledWith(1, "https://example.com", "_blank");
    expect(open).toHaveBeenNthCalledWith(2, "http://example.com", "_blank");
  });

  it("invokes toggle_clipboard_favorite in the Tauri runtime", async () => {
    setTauriRuntime(true);
    invoke.mockResolvedValue(true);
    const { toggleClipboardFavorite } = await import("./tauri");

    await expect(toggleClipboardFavorite("abc")).resolves.toBe(true);
    expect(invoke).toHaveBeenCalledWith("toggle_clipboard_favorite", { id: "abc" });
  });
});
