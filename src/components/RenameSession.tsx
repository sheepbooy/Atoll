import { Check, Pencil, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { saveAlias, sessionAlias } from "../sessionWorkspace";
import type { SessionSummary } from "../tauri";

export function RenameSession({ session, done }: { session: SessionSummary; done: () => void }) {
  const { t } = useTranslation();
  const [value, setValue] = useState(() => sessionAlias(session));
  const [error, setError] = useState(false);
  return (
    <form className="work-tools alias-editor" data-no-drag onSubmit={e => {
      e.preventDefault();
      if (saveAlias(session, value)) done(); else setError(true);
    }} onKeyDown={e => {
      e.stopPropagation();
      if (e.key === "Escape" && !e.nativeEvent.isComposing) done();
    }}>
      <label className="work-search">
        <Pencil size={13} />
        <input autoFocus value={value} onChange={e => setValue(e.target.value)} maxLength={64}
          aria-label={t("workspace.rename")} placeholder={t("workspace.resetAlias")} />
      </label>
      {error && <span role="alert">{t("workspace.saveFailed")}</span>}
      <button type="submit" className="work-action is-active"><Check size={13}/>{t("workspace.save")}</button>
      <button type="button" className="work-action" onClick={done}><X size={13}/>{t("workspace.cancel")}</button>
    </form>
  );
}
