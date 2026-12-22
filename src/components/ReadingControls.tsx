import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { changeReadingPrefs, fitPanelHeight, useReadingPrefs } from "../readingPrefs";
import { SettingsSlider, SettingsToggle } from "../SettingsControls";

export function PanelSizeSettings() {
  const { t } = useTranslation();
  const { height } = useReadingPrefs();
  return <div className="settings-card">
    <div className="settings-card-head">
      <span className="settings-card-title">{t("workspace.height")} · {fitPanelHeight(height)} px</span>
      <div className="settings-segmented">
        {[500, 680, 800].map((h, i) => <button key={h} type="button" aria-pressed={height === h}
          className={`settings-segment${height === h ? " is-active" : ""}`} onClick={() => changeReadingPrefs({ height: h })}>
          {t(["workspace.standard", "workspace.comfort", "workspace.large"][i])}
        </button>)}
      </div>
    </div>
    <span className="settings-card-desc">{t("workspace.heightHint")}</span>
  </div>;
}

export function PanelGrip({ onDragging }: { onDragging: (active: boolean) => void }) {
  const { height } = useReadingPrefs();
  const { t } = useTranslation();
  const start = useRef<{ y: number; height: number }>();
  const drag = useRef(onDragging);
  drag.current = onDragging;
  function finish() {
    if (!start.current) return;
    start.current = undefined;
    changeReadingPrefs({});
    drag.current(false);
  }
  useEffect(() => finish, []);
  return <div className="panel-grip" data-no-drag role="slider" aria-orientation="vertical"
    aria-label={t("workspace.height")} aria-valuemin={420} aria-valuemax={fitPanelHeight(900)}
    aria-valuenow={fitPanelHeight(height)} title={t("workspace.heightHint")} tabIndex={0}
    onPointerDown={e => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current(true);
      start.current = { y: e.screenY, height: fitPanelHeight(height) };
    }}
    onPointerMove={e => {
      if (!start.current) return;
      const value = fitPanelHeight(start.current.height + e.screenY - start.current.y);
      if (height !== value) changeReadingPrefs({ height: value }, false);
    }}
    onLostPointerCapture={finish}
    onDoubleClick={() => changeReadingPrefs({ height: 680 })}
    onKeyDown={e => {
      if (!["ArrowDown", "ArrowUp"].includes(e.key)) return;
      e.preventDefault();
      changeReadingPrefs({ height: fitPanelHeight(fitPanelHeight(height) + (e.key === "ArrowUp" ? 20 : -20)) });
    }}
  />;
}

export function ArtworkSettings({ enabled }: { enabled: boolean }) {
  const { t } = useTranslation();
  const prefs = useReadingPrefs();
  return <>
    <SettingsToggle label={t("workspace.black")} desc={t("workspace.blackHint")} checked={prefs.black}
      onChange={black => changeReadingPrefs({ black })}/>
    <SettingsToggle label={t("workspace.contrast")} desc={t("workspace.contrastHint")} checked={prefs.contrast}
      onChange={contrast => changeReadingPrefs({ contrast })}/>
    {enabled && !prefs.black && <>
      <SettingsSlider label={t("workspace.opacity")} desc={t("workspace.opacityHint")} value={prefs.opacity} unit="%" min={0} max={100}
        onChange={opacity => changeReadingPrefs({ opacity })}/>
      <SettingsSlider label={t("workspace.blur")} desc={t("workspace.blurHint")} value={prefs.blur} unit="px" min={0} max={32}
        onChange={blur => changeReadingPrefs({ blur })}/>
    </>}
  </>;
}
