import {
  CircleCheck, CircleAlert,
} from "lucide-react";
import {
  useTranslation,
} from "react-i18next";

export function UpdateNotice({
  notice,
  onDismiss,
}: {
  notice: import("../hooks/useUpdater").UpdateMessage;
  onDismiss: () => void;
}) {
  const { t } = useTranslation();
  const Icon = "error" in notice ? CircleAlert : CircleCheck;

  return (
    <div
      className="update-notice-layer"
      data-no-drag
      onMouseDown={(event) => event.stopPropagation()}
      onClick={onDismiss}
    >
      <div
        className="update-notice-card"
        role="alertdialog"
        aria-labelledby="update-notice-title"
        aria-describedby="update-notice-desc"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="update-notice-icon-wrap" aria-hidden="true">
          <Icon size={28} strokeWidth={1.75} />
        </div>
        <p id="update-notice-title" className="update-notice-title">
          {t("error" in notice ? "workspace.updateError" : "update.noticeTitle")}
        </p>
        <p id="update-notice-desc" className="update-notice-desc">
          {"error" in notice ? t(notice.error === "check" ? "workspace.checkError" : "workspace.installError")
            : t("update.noticeDesc", { version: notice.version })}
        </p>
        <button type="button" className="update-notice-button" onClick={onDismiss}>
          {t("update.ok")}
        </button>
      </div>
    </div>
  );
}
