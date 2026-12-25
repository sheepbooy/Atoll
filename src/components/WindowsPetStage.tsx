import type { RefObject } from "react";
import type { useTranslation } from "react-i18next";
import { AtollLogo, type AtollActivity, type AtollReaction } from "../AtollLogo";
import { useWindowsPetDrag } from "../hooks/useWindowsPetDrag";
import { showWindowsPetContextMenu, type WindowsPetSize } from "../tauri";
import type { ReminderSnapshot } from "../tauri/reminders";
import { CompactReminder } from "./CompactReminder";

const PET_MASCOT_SIZE: Record<WindowsPetSize, number> = {
  small: 54,
  medium: 68,
  large: 86,
};

export interface WindowsPetStageProps {
  t: ReturnType<typeof useTranslation>["t"];
  petSize: WindowsPetSize;
  atollActivity: AtollActivity;
  appLogoState: string;
  online: boolean;
  pendingCount: number;
  sessionsCount: number;
  hooksNeedAttention: boolean;
  hookAttention: string;
  updateAvailable: boolean;
  updateVersion: string | null;
  idleIntervalMin: number;
  idleDurationMin: number;
  logoReaction: AtollReaction | null;
  logoReactionKey: number;
  logoStashLevel: number;
  dragOverIsland: boolean;
  motionPaused: boolean;
  reminders?: ReminderSnapshot;
  onOpenReminders?: () => void;
  onOpenHooks: () => void;
  dragEnabled: boolean;
  onDragActiveChange?: (active: boolean) => void;
  atollIndicatorRef: RefObject<HTMLSpanElement>;
}

export function WindowsPetStage({
  t,
  petSize,
  atollActivity,
  appLogoState,
  online,
  pendingCount,
  sessionsCount,
  hooksNeedAttention,
  hookAttention,
  updateAvailable,
  updateVersion,
  idleIntervalMin,
  idleDurationMin,
  logoReaction,
  logoReactionKey,
  logoStashLevel,
  dragOverIsland,
  motionPaused,
  reminders,
  onOpenReminders,
  onOpenHooks,
  dragEnabled,
  onDragActiveChange,
  atollIndicatorRef,
}: WindowsPetStageProps) {
  const { isDragging, handlers } = useWindowsPetDrag(dragEnabled, onDragActiveChange);
  const mascotSize = PET_MASCOT_SIZE[petSize] ?? PET_MASCOT_SIZE.medium;
  const effectiveActivity: AtollActivity = !online ? "dead" : atollActivity;
  const title = updateAvailable
    ? t("update.available", { version: updateVersion })
    : hooksNeedAttention && hookAttention
      ? hookAttention
      : t("header.clickToOpen");

  return (
    <div
      className={`windows-pet-stage is-size-${petSize} is-app-${appLogoState}${isDragging ? " is-dragging" : ""}${dragOverIsland ? " is-feeding" : ""}`}
      title={title}
      {...handlers}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        void showWindowsPetContextMenu().catch(() => undefined);
      }}
    >
      <span className="windows-pet-shadow" aria-hidden="true" />
      <span
        className={`windows-pet-body atoll-indicator-wrap${hooksNeedAttention ? " is-hook-attention" : ""}`}
        ref={atollIndicatorRef}
      >
        <AtollLogo
          size={mascotSize}
          activity={effectiveActivity}
          idleIntervalSec={idleIntervalMin * 60}
          idleDurationSec={idleDurationMin * 60}
          motionPaused={motionPaused}
          reaction={logoReaction}
          reactionKey={logoReactionKey}
          stashLevel={logoStashLevel}
          mouthOpen={dragOverIsland}
          interactive={false}
        />
      </span>

      {reminders && onOpenReminders ? (
        <div className="windows-pet-reminder-slot" data-no-drag>
          <CompactReminder snapshot={reminders} small onOpen={onOpenReminders} />
        </div>
      ) : null}

      {pendingCount > 0 ? (
        <span className="windows-pet-pending-badge pending-badge-slot">
          <span
            className="pending-badge"
            aria-label={t("header.pendingAria", { count: pendingCount })}
          >
            {pendingCount > 99 ? "99+" : pendingCount}
          </span>
        </span>
      ) : null}

      {hooksNeedAttention ? (
        <button
          type="button"
          className="windows-pet-hook-alert"
          data-no-drag
          aria-label={hookAttention || t("menu.agentHooks")}
          title={hookAttention || t("menu.agentHooks")}
          onClick={(event) => {
            event.stopPropagation();
            onOpenHooks();
          }}
        />
      ) : (
        <span
          className={`windows-pet-status-dot listener-dot${online ? " online" : ""}${sessionsCount > 0 ? " is-working" : ""}`}
          title={
            online
              ? sessionsCount > 0
                ? `${t("header.listening")} (${sessionsCount})`
                : t("header.listening")
              : t("header.offline")
          }
        />
      )}
    </div>
  );
}
