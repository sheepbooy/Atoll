import { useEffect, useRef, useState } from "react";
import {
  checkAppUpdate,
  getAppVersion,
  installAppUpdate,
  UPDATE_INITIAL_DELAY_MS,
  UPDATE_RECHECK_MS,
  type AppUpdateState,
} from "../appUpdate";

export type UpdateMessage = { version: string } | { error: "check" | "install" };

export function useUpdater({
  closeMenu,
  offlineMode = false,
}: {
  closeMenu: () => void;
  offlineMode?: boolean;
}) {
  const [updateState, setUpdateState] = useState<AppUpdateState>({ status: "idle" });
  const [updateNotice, setUpdateNotice] = useState<UpdateMessage | null>(null);
  const offline = useRef(offlineMode);
  offline.current = offlineMode;
  const updateCheckInFlightRef = useRef(false);
  const updateNoticeTimerRef = useRef<number | null>(null);

  useEffect(() => {
    if (!updateNotice) {
      return;
    }

    function closeOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") {
        dismissUpdateNotice();
      }
    }

    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [updateNotice]);

  useEffect(() => {
    return () => {
      if (updateNoticeTimerRef.current !== null) {
        window.clearTimeout(updateNoticeTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (offlineMode) {
      return;
    }
    let cancelled = false;

    const runSilentCheck = async () => {
      if (updateCheckInFlightRef.current) {
        return;
      }
      updateCheckInFlightRef.current = true;
      const result = await checkAppUpdate();
      updateCheckInFlightRef.current = false;
      if (cancelled || result.status === "error") {
        return;
      }
      setUpdateState(result);
    };

    const initialTimer = window.setTimeout(() => {
      if (!cancelled) {
        void runSilentCheck();
      }
    }, UPDATE_INITIAL_DELAY_MS);

    const intervalId = window.setInterval(() => {
      if (!cancelled) {
        void runSilentCheck();
      }
    }, UPDATE_RECHECK_MS);

    return () => {
      cancelled = true;
      window.clearTimeout(initialTimer);
      window.clearInterval(intervalId);
    };
  }, [offlineMode]);

  const updateAvailable = !offlineMode && updateState.status === "available";
  const updateVersion =
    updateState.status === "available" || updateState.status === "downloading"
      ? updateState.version
      : null;
  const updateDownloading = updateState.status === "downloading";
  const updateDownloadProgress =
    updateState.status === "downloading" ? updateState.progress : 0;
  const updateChecking = updateState.status === "checking";

  function dismissUpdateNotice() {
    setUpdateNotice(null);
    if (updateNoticeTimerRef.current !== null) {
      window.clearTimeout(updateNoticeTimerRef.current);
      updateNoticeTimerRef.current = null;
    }
  }

  function showUpdateNotice(message: UpdateMessage) {
    dismissUpdateNotice();
    setUpdateNotice(message);
    updateNoticeTimerRef.current = window.setTimeout(() => {
      dismissUpdateNotice();
    }, 5000);
  }

  async function handleCheckForUpdates() {
    closeMenu();
    if (offlineMode || updateCheckInFlightRef.current || updateDownloading) {
      return;
    }
    updateCheckInFlightRef.current = true;
    setUpdateState({ status: "checking" });
    const result = await checkAppUpdate();
    updateCheckInFlightRef.current = false;
    if (offline.current || result.status === "error") {
      if (!offline.current) showUpdateNotice({ error: "check" });
      setUpdateState({ status: "idle" });
      return;
    }
    setUpdateState(result);
    if (result.status === "idle") {
      const version = await getAppVersion().catch(() => null);
      if (!offline.current) showUpdateNotice(version ? { version } : { error: "check" });
    }
  }

  async function handleInstallUpdate() {
    if (offlineMode || updateCheckInFlightRef.current || !updateAvailable || !updateVersion) {
      return;
    }
    closeMenu();
    updateCheckInFlightRef.current = true;
    setUpdateState({ status: "downloading", version: updateVersion, progress: 0 });
    try {
      await installAppUpdate((progress) => {
        setUpdateState({ status: "downloading", version: updateVersion, progress });
      });
    } catch {
      setUpdateState({ status: "idle" });
      showUpdateNotice({ error: "install" });
    } finally {
      updateCheckInFlightRef.current = false;
    }
  }

  return {
    updateState,
    updateNotice,
    updateAvailable,
    updateVersion,
    updateDownloading,
    updateDownloadProgress,
    updateChecking,
    dismissUpdateNotice,
    showUpdateNotice,
    handleCheckForUpdates,
    handleInstallUpdate,
  };
}
