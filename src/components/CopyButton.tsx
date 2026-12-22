import { useEffect, useRef, useState } from "react";
import { Check, Copy, AlertCircle } from "lucide-react";
import { useTranslation } from "react-i18next";
import { copyWorkspaceText } from "../tauri";

export function CopyButton({ label, value }: { label: string; value: () => string }) {
  const { t } = useTranslation();
  const [state, setState] = useState<"idle" | "copied" | "copyFailed">("idle");
  const timer = useRef<number>();
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const title = state === "idle" ? label : t("workspace." + state);
  const Icon = state === "idle" ? Copy : state === "copied" ? Check : AlertCircle;
  return (
    <button className="work-action" type="button" title={title} aria-label={title} data-no-drag
      onClick={async () => {
        try {
          await copyWorkspaceText(value());
          setState("copied");
        } catch { setState("copyFailed"); }
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => setState("idle"), 2000);
      }}>
      <Icon size={13} />{title}
    </button>
  );
}
