import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { LaunchAtLoginSetting } from "./LaunchAtLoginSetting";
import { getAutostartStatus, openLoginItemsSettings, setAutostartEnabled } from "../tauri";
import "../i18n";

vi.mock("../tauri", () => ({
  getAutostartStatus: vi.fn(),
  setAutostartEnabled: vi.fn(),
  openLoginItemsSettings: vi.fn(),
}));

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(getAutostartStatus).mockResolvedValue("disabled");
  vi.mocked(setAutostartEnabled).mockResolvedValue(undefined);
  vi.mocked(openLoginItemsSettings).mockResolvedValue(undefined);
});

async function ready() {
  render(<LaunchAtLoginSetting />);
  const control = screen.getByRole("switch", { name: "Launch at login" });
  await waitFor(() => expect(control).toBeEnabled());
  return control;
}

it("allows first registration when there is no login record", async () => {
  const control = await ready();
  expect(control).not.toBeChecked();
  expect(setAutostartEnabled).not.toHaveBeenCalled();
  vi.mocked(getAutostartStatus).mockResolvedValue("enabled");
  fireEvent.click(control);
  await waitFor(() => expect(control).toBeChecked());
  expect(setAutostartEnabled).toHaveBeenCalledWith(true);
});

it("lets the user click a pending switch to open system settings without registering twice", async () => {
  vi.mocked(getAutostartStatus).mockResolvedValue("requiresApproval");
  const control = await ready();
  fireEvent.click(control);
  expect(openLoginItemsSettings).toHaveBeenCalledOnce();
  expect(setAutostartEnabled).not.toHaveBeenCalled();
});

it("uses the system state after both enabling and disabling", async () => {
  const control = await ready();
  vi.mocked(getAutostartStatus).mockResolvedValueOnce("enabled");
  fireEvent.click(control);
  expect(control).toBeDisabled();
  await waitFor(() => expect(control).toBeChecked());
  fireEvent.click(control);
  await waitFor(() => expect(control).not.toBeChecked());
  expect(setAutostartEnabled).toHaveBeenNthCalledWith(1, true);
  expect(setAutostartEnabled).toHaveBeenNthCalledWith(2, false);
});

it("reports a registration error instead of silently resetting the switch", async () => {
  vi.mocked(setAutostartEnabled).mockRejectedValueOnce("Invalid signature");
  const control = await ready();
  fireEvent.click(control);
  expect(await screen.findByRole("alert")).toHaveTextContent("Invalid signature");
  expect(control).not.toBeChecked();
  expect(control).toBeEnabled();
});

it("preserves enabled state when the system refuses to unregister", async () => {
  vi.mocked(getAutostartStatus).mockResolvedValue("enabled");
  vi.mocked(setAutostartEnabled).mockRejectedValueOnce("Denied");
  const control = await ready();
  fireEvent.click(control);
  expect(await screen.findByRole("alert")).toHaveTextContent("Denied");
  expect(control).toBeChecked();
});

it("does not report success if registration returns without changing the system setting", async () => {
  const control = await ready();
  fireEvent.click(control);
  expect(await screen.findByRole("alert")).toHaveTextContent("did not confirm");
  expect(control).not.toBeChecked();
});

it("treats pending consent separately and refreshes when returning from System Settings", async () => {
  const control = await ready();
  vi.mocked(getAutostartStatus).mockResolvedValueOnce("requiresApproval");
  fireEvent.click(control);
  const open = await screen.findByRole("button", { name: "Open Login Items" });
  expect(control).not.toBeChecked();
  expect(openLoginItemsSettings).not.toHaveBeenCalled();
  fireEvent.click(open);
  expect(openLoginItemsSettings).toHaveBeenCalledOnce();
  vi.mocked(getAutostartStatus).mockResolvedValueOnce("enabled");
  fireEvent.focus(window);
  await waitFor(() => expect(control).toBeChecked());
  expect(control).toBeEnabled();
});
