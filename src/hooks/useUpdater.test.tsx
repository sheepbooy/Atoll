import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { checkAppUpdate, installAppUpdate } from "../appUpdate";
import { useUpdater } from "./useUpdater";

vi.mock("../appUpdate", () => ({
  checkAppUpdate: vi.fn(), installAppUpdate: vi.fn(),
  UPDATE_INITIAL_DELAY_MS: 3000, UPDATE_RECHECK_MS: 60000,
}));
afterEach(() => { vi.useRealTimers(); vi.clearAllMocks(); });

it("blocks both manual and scheduled update traffic offline, including a previously offered download", async () => {
  vi.useFakeTimers();
  vi.mocked(checkAppUpdate).mockResolvedValue({ status: "available", version: "2" });
  const { result, rerender } = renderHook(offlineMode => useUpdater({ offlineMode, closeMenu: vi.fn() }),
    { initialProps: false });
  await act(async () => { await vi.advanceTimersByTimeAsync(3000); });
  expect(result.current.updateAvailable).toBe(true);
  rerender(true);
  expect(result.current.updateAvailable).toBe(false);
  await act(async () => {
    await result.current.handleCheckForUpdates();
    await result.current.handleInstallUpdate();
    await vi.advanceTimersByTimeAsync(61000);
  });
  expect(checkAppUpdate).toHaveBeenCalledTimes(1);
  expect(installAppUpdate).not.toHaveBeenCalled();
});

it("shows distinct errors for a failed manual check and a failed installation", async () => {
  vi.mocked(checkAppUpdate).mockResolvedValueOnce({ status: "error", message: "network" })
    .mockResolvedValueOnce({ status: "available", version: "2" });
  vi.mocked(installAppUpdate).mockRejectedValueOnce(new Error("download"));
  const { result } = renderHook(() => useUpdater({ closeMenu: vi.fn() }));
  await act(() => result.current.handleCheckForUpdates());
  expect(result.current.updateNotice).toEqual({ error: "check" });
  await act(() => result.current.handleCheckForUpdates());
  await act(() => result.current.handleInstallUpdate());
  expect(result.current.updateNotice).toEqual({ error: "install" });
});
