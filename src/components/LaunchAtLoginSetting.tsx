import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingsToggle } from "../SettingsControls";
import {
  getAutostartStatus,
  openLoginItemsSettings,
  setAutostartEnabled,
  type AutostartStatus,
} from "../tauri";

export function LaunchAtLoginSetting() {
  const { t } = useTranslation("settings");
  const [status, setStatus] = useState<AutostartStatus>();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<{ key: string; detail?: string }>();
  const writing = useRef(false);
  const revision = useRef(0);

  // Read only while Settings is visible. A focus change can follow an edit in System Settings.
  async function refresh() {
    if (writing.current) return;
    const id = ++revision.current;
    try {
      const next = await getAutostartStatus();
      if (id !== revision.current) return;
      setStatus(next);
      setError(undefined);
    } catch (err) {
      if (id === revision.current) setError({ key: "general.launchAtLoginReadFailed", detail: String(err) });
    }
  }

  useEffect(() => {
    void refresh();
    window.addEventListener("focus", refresh);
    return () => {
      ++revision.current;
      window.removeEventListener("focus", refresh);
    };
  }, []);

  async function change(enabled: boolean) {
    if (writing.current) return;
    writing.current = true;
    ++revision.current;
    setSaving(true);
    setError(undefined);
    try {
      await setAutostartEnabled(enabled);
      const actual = await getAutostartStatus();
      setStatus(actual);
      if (actual !== "requiresApproval" && actual !== (enabled ? "enabled" : "disabled")) {
        setError({ key: "general.launchAtLoginUnchanged" });
      }
    } catch (err) {
      // macOS may report an authorization error after creating a pending login item.
      const actual = await getAutostartStatus().catch(() => undefined);
      if (actual) setStatus(actual);
      if (actual !== "requiresApproval") setError({ key: "general.launchAtLoginFailed", detail: String(err) });
    } finally {
      writing.current = false;
      setSaving(false);
    }
  }

  const pending = status === "requiresApproval";
  function requestApproval() {
    void openLoginItemsSettings().catch(err =>
      setError({ key: "general.launchAtLoginApproval", detail: String(err) }));
  }

  const description = saving ? t("general.launchAtLoginSaving")
    : pending ? t("general.launchAtLoginApproval")
    : status === "unavailable" ? t("general.launchAtLoginUnavailable")
    : status ? t("general.launchAtLoginDesc") : t("general.launchAtLoginLoading");

  return (
    <SettingsToggle
      keywords="开机自启 登录 launch startup login"
      label={t("general.launchAtLoginLabel")}
      checked={status === "enabled"}
      disabled={saving || !status || status === "unavailable"}
      onChange={pending ? requestApproval : change}
      desc={<>
        {error ? <span role="alert">{t(error.key)} {error.detail}</span> : description}
        {pending && <button type="button" className="settings-segment is-active" data-no-drag
          onClick={requestApproval}>
          {t("general.launchAtLoginOpen")}
        </button>}
        {error && !pending && <button type="button" className="settings-segment is-active" data-no-drag
          onClick={() => void refresh()}>{t("general.launchAtLoginRetry")}</button>}
      </>}
    />
  );
}
