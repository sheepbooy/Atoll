import { Search } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AppLanguage } from "./i18n";
import type { UsageDisplayMode } from "./displayPrefs";
import { formatSalaryEarnings } from "./salaryFormat";
import { DEFAULT_SALARY_SETTINGS, type SalarySettings } from "./salarySettings";
import { useSalaryTicker } from "./hooks/useSalaryTicker";
import {
  SettingsLanguageToggle,
  SettingsNavCard,
  SettingsToggle,
} from "./SettingsControls";

export type FoldedIslandSize = "small" | "regular";

export interface SettingsViewProps {
  launchAtLogin: boolean;
  launchAtLoginBusy?: boolean;
  onChangeLaunchAtLogin: (enabled: boolean) => void;
  language: AppLanguage;
  onChangeLanguage: (language: AppLanguage) => void;
  onOpenHooks: () => void;
  onOpenTokens: () => void;
  onOpenUsage: () => void;
  onOpenReleaseNotes: () => void;
  availableVersion?: string;
  onOpenIsland: () => void;
  onOpenMedia: () => void;
  onOpenBluetooth: () => void;
  onOpenClipboard: () => void;
  onOpenSessions: () => void;
  onOpenMascot: () => void;
  onOpenNotifications: () => void;
  onOpenRules: () => void;
  onOpenShortcuts: () => void;
  todayLabel: string;
  /** Display mode of the token-activity badge; "salary" ticks live. */
  todayBadgeMode?: UsageDisplayMode;
  salarySettings?: SalarySettings;
  usageDisplaySummary: string;
  hooksSummary: string;
  hooksNeedAttention: boolean;
  hooksAllConnected: boolean;
  showMediaSettings: boolean;
  mediaCardEnabled: boolean;
  showBluetoothSettings: boolean;
  bluetoothCardEnabled: boolean;
  clipboardHistoryEnabled: boolean;
  noticeModeLabel: string;
  shortcutsEnabled: boolean;
  offlineMode?: boolean;
  onChangeOfflineMode?: (enabled: boolean) => void;
  onExportDiagnostics?: () => Promise<string | null>;
}

export function SettingsView({
  launchAtLogin,
  launchAtLoginBusy = false,
  onChangeLaunchAtLogin,
  language,
  onChangeLanguage,
  onOpenHooks,
  onOpenTokens,
  onOpenUsage,
  onOpenReleaseNotes,
  availableVersion,
  onOpenIsland,
  onOpenMedia,
  onOpenBluetooth,
  onOpenClipboard,
  onOpenSessions,
  onOpenMascot,
  onOpenNotifications,
  onOpenRules,
  onOpenShortcuts,
  todayLabel,
  todayBadgeMode = "tokens",
  salarySettings,
  usageDisplaySummary,
  hooksSummary,
  hooksNeedAttention,
  hooksAllConnected,
  showMediaSettings,
  mediaCardEnabled,
  showBluetoothSettings,
  bluetoothCardEnabled,
  clipboardHistoryEnabled,
  noticeModeLabel,
  shortcutsEnabled,
  offlineMode = false,
  onChangeOfflineMode,
  onExportDiagnostics,
}: SettingsViewProps) {
  const { t } = useTranslation("settings");
  const [query, setQuery] = useState("");
  const [noResults, setNoResults] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!body.current) return;
    const needle = query.trim().toLowerCase();
    let found = false;
    for (const section of body.current.querySelectorAll<HTMLElement>(".settings-section")) {
      const group = section.querySelector(".settings-section-label")?.textContent ?? "";
      let visible = false;
      for (const card of section.querySelectorAll<HTMLElement>(":scope > .settings-card, :scope > .settings-nav-card")) {
        const text = [group, section.dataset.keywords, card.dataset.keywords, card.textContent].join(" ").toLowerCase();
        card.hidden = !text.includes(needle);
        visible ||= !card.hidden;
      }
      section.hidden = !visible;
      found ||= visible;
    }
    body.current.scrollTop = 0;
    setNoResults(!found);
  }, [query, language, showMediaSettings, showBluetoothSettings]);
  const [diagExported, setDiagExported] = useState(false);

  return (
    <div className="settings-view search-settings" data-no-drag>
      <label className="work-search"><Search size={14}/>
        <input type="search" value={query} aria-label={t("common:workspace.settingsSearch")}
          placeholder={t("common:workspace.settingsSearch")} onChange={e => setQuery(e.target.value)}
          onKeyDown={e => { if (e.key === "Escape") setQuery(""); e.stopPropagation(); }}/>
      </label>
      <div className="settings-body" ref={body}>
        {noResults && <div className="chat-empty">{t("common:workspace.noResults")}</div>}
        <div className="settings-section">
          <span className="settings-section-label">{t("section.general")}</span>
          <SettingsLanguageToggle language={language} onChange={onChangeLanguage} />
          <SettingsToggle
            keywords="开机自启 登录 launch startup login"
            label={t("general.launchAtLoginLabel")}
            desc={t("general.launchAtLoginDesc")}
            checked={launchAtLogin}
            disabled={launchAtLoginBusy}
            onChange={onChangeLaunchAtLogin}
          />
          {onChangeOfflineMode ? (
            <SettingsToggle
              keywords="离线 网络 offline network"
              label={t("general.offlineModeLabel")}
              desc={t("general.offlineModeDesc")}
              checked={offlineMode}
              onChange={onChangeOfflineMode}
            />
          ) : null}
          <SettingsNavCard
            keywords="更新说明 版本 日志 release notes changelog update version"
            title={t("pages.releaseNotesTitle")}
            desc={t("pages.releaseNotesDesc")}
            badge={availableVersion ? t("pages.availableRelease", { version: availableVersion }) : undefined}
            badgeTone="installed"
            onClick={onOpenReleaseNotes}
          />
          {onExportDiagnostics ? (
            <div className="settings-card" data-keywords="诊断 导出 diagnostics export">
              <div className="settings-card-head">
                <span className="settings-card-title">{t("general.diagnosticsLabel")}</span>
                <button
                  type="button"
                  className="settings-segment is-active"
                  onClick={() => {
                    onExportDiagnostics()
                      .then((path) => {
                        if (path) {
                          setDiagExported(true);
                          window.setTimeout(() => setDiagExported(false), 2500);
                        }
                      })
                      .catch(() => undefined);
                  }}
                  data-no-drag
                >
                  {diagExported ? t("general.diagnosticsExported") : t("general.diagnosticsExport")}
                </button>
              </div>
              <span className="settings-card-desc">{t("general.diagnosticsDesc")}</span>
            </div>
          ) : null}
        </div>

        <div className="settings-section">
          <span className="settings-section-label">{t("section.appearance")}</span>
          <SettingsNavCard
            keywords="屏幕 显示器 高度 大小 尺寸 动效 省电 monitor display height size energy"
            title={t("pages.islandTitle")}
            desc={t("pages.islandDesc")}
            onClick={onOpenIsland}
          />
          <SettingsNavCard
            keywords="吉祥物 角色 mascot"
            title={t("pages.mascotTitle")}
            desc={t("pages.mascotDesc")}
            onClick={onOpenMascot}
          />
        </div>

        {showMediaSettings ? (
          <div className="settings-section" data-keywords="歌词 音乐 背景 封面 磨砂 模糊 透明度 高对比度 纯黑 lyrics music background artwork blur contrast opacity">
            <span className="settings-section-label">{t("section.media")}</span>
            <SettingsNavCard
              title={t("pages.mediaTitle")}
              desc={t("pages.mediaDesc")}
              badge={mediaCardEnabled ? t("badge.on") : t("badge.off")}
              badgeTone={mediaCardEnabled ? "installed" : ""}
              onClick={onOpenMedia}
            />
          </div>
        ) : null}

        {showBluetoothSettings ? (
          <div className="settings-section">
            <span className="settings-section-label">{t("section.bluetooth")}</span>
            <SettingsNavCard
              keywords="蓝牙 耳机 bluetooth"
              title={t("pages.bluetoothTitle")}
              desc={t("pages.bluetoothDesc")}
              badge={bluetoothCardEnabled ? t("badge.on") : t("badge.off")}
              badgeTone={bluetoothCardEnabled ? "installed" : ""}
              onClick={onOpenBluetooth}
            />
          </div>
        ) : null}

        <div className="settings-section" data-keywords="剪贴板 clipboard">
          <span className="settings-section-label">{t("section.clipboard")}</span>
          <SettingsNavCard
            title={t("pages.clipboardTitle")}
            desc={t("pages.clipboardDesc")}
            badge={clipboardHistoryEnabled ? t("badge.on") : t("badge.off")}
            badgeTone={clipboardHistoryEnabled ? "installed" : ""}
            onClick={onOpenClipboard}
          />
        </div>

        <div className="settings-section" data-keywords="通知 专注 提醒 notifications">
          <span className="settings-section-label">{t("section.notifications")}</span>
          <SettingsNavCard
            title={t("pages.notificationsTitle")}
            desc={t("pages.notificationsDesc")}
            badge={noticeModeLabel}
            badgeTone="installed"
            onClick={onOpenNotifications}
          />
        </div>

        <div className="settings-section" data-keywords="规则 审批 自动放行 rules approval">
          <span className="settings-section-label">{t("section.rules")}</span>
          <SettingsNavCard
            title={t("pages.rulesTitle")}
            desc={t("pages.rulesDesc")}
            onClick={onOpenRules}
          />
        </div>

        <div className="settings-section" data-keywords="快捷键 键盘 快捷方式 keyboard shortcuts hotkey">
          <span className="settings-section-label">{t("section.shortcuts")}</span>
          <SettingsNavCard
            title={t("pages.shortcutsTitle")}
            desc={t("pages.shortcutsDesc")}
            badge={shortcutsEnabled ? t("badge.on") : t("badge.off")}
            badgeTone={shortcutsEnabled ? "installed" : ""}
            onClick={onOpenShortcuts}
          />
        </div>

        <div className="settings-section" data-keywords="归档 聊天 会话 archive sessions">
          <span className="settings-section-label">{t("section.sessions")}</span>
          <SettingsNavCard
            title={t("pages.sessionsTitle")}
            desc={t("pages.sessionsDesc")}
            onClick={onOpenSessions}
          />
        </div>

        <div className="settings-section" data-keywords="用量 token usage">
          <span className="settings-section-label">{t("section.usage")}</span>
          <SettingsNavCard
            keywords="价格 薪水 秒薪 预算 费用 模型 salary pricing budget cost"
            title={t("usage.displayPricingTitle")}
            desc={t("usage.displayPricingDesc")}
            badge={usageDisplaySummary}
            badgeTone="installed"
            onClick={onOpenUsage}
          />
          <SettingsNavCard
            keywords="热力图 活动 heatmap activity"
            title={t("usage.tokenActivityTitle")}
            desc={t("usage.tokenActivityDesc")}
            badge={
              todayBadgeMode === "salary" ? (
                <SalaryTodayBadgeLabel salarySettings={salarySettings} />
              ) : (
                todayLabel
              )
            }
            badgeTone="installed"
            onClick={onOpenTokens}
          />
        </div>

        <div className="settings-section" data-keywords="hooks agent 集成 钩子">
          <span className="settings-section-label">{t("section.integrations")}</span>
          <SettingsNavCard
            title={t("integrations.agentHooksTitle")}
            desc={t("integrations.agentHooksDesc")}
            badge={hooksSummary}
            badgeTone={hooksNeedAttention ? "missing" : hooksAllConnected ? "installed" : ""}
            onClick={onOpenHooks}
          />
        </div>
      </div>
    </div>
  );
}

function SalaryTodayBadgeLabel({ salarySettings }: { salarySettings?: SalarySettings }) {
  const { t } = useTranslation("settings");
  const salary = salarySettings ?? DEFAULT_SALARY_SETTINGS;
  const earned = useSalaryTicker(salarySettings, true);
  return (
    <>
      {t("usage.todaySalary", {
        amount: formatSalaryEarnings(earned, salary.currency, 0, earned),
      })}
    </>
  );
}
