import { useCallback, useEffect, useState } from "react";
import {
  NowPlayingTrack,
  getNowPlaying,
  getMediaCardEnabled,
  getArtworkBackdropEnabled,
  onNowPlayingChanged,
  setMediaCardEnabled,
  setArtworkBackdropEnabled,
} from "../tauri";
import { manageAsyncUnlisten } from "../asyncUnlisten";
import { useReadingPrefs } from "../readingPrefs";
import { prepareArtworkBackdrop } from "../artwork";

export function useNowPlaying() {
  const { blur, black } = useReadingPrefs();
  const [nowPlayingTrack, setNowPlayingTrack] = useState<NowPlayingTrack | null>(null);
  const [mediaCardEnabled, setMediaCardEnabledState] = useState(true);
  const [artworkBackdropEnabled, setArtworkBackdropEnabledState] = useState(false);
  const [artworkIsDark, setArtworkIsDark] = useState(false);
  const [artworkWashUrl, setArtworkWashUrl] = useState<string | null>(null);

  useEffect(() => {
    let received = false;
    let cancelled = false;
    getNowPlaying().then(track => { if (!received && !cancelled) setNowPlayingTrack(track); }).catch(() => undefined);
    getMediaCardEnabled()
      .then(setMediaCardEnabledState)
      .catch(() => undefined);
    getArtworkBackdropEnabled()
      .then(setArtworkBackdropEnabledState)
      .catch(() => undefined);
    const unsubscribe = manageAsyncUnlisten(
      onNowPlayingChanged((track) => {
        received = true;
        setNowPlayingTrack(track);
      }),
    );
    return () => {
      cancelled = true;
      unsubscribe();
    };
  }, []);

  // Re-test backdrop luminance and pre-bake blurred wash whenever artwork changes.
  useEffect(() => {
    const base64 = nowPlayingTrack?.artworkBase64;
    if (!base64 || black || !artworkBackdropEnabled) {
      setArtworkWashUrl(null);
      return;
    }
    let cancelled = false;
    prepareArtworkBackdrop(base64, blur).then(({ isDark, washUrl }) => {
      if (!cancelled) {
        setArtworkIsDark(isDark);
        setArtworkWashUrl(washUrl);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [nowPlayingTrack?.artworkBase64, blur, black, artworkBackdropEnabled]);

  const handleChangeMediaCardEnabled = useCallback((enabled: boolean) => {
    setMediaCardEnabledState(enabled);
    setMediaCardEnabled(enabled).catch(() => undefined);
  }, []);

  const handleChangeArtworkBackdropEnabled = useCallback((enabled: boolean) => {
    setArtworkBackdropEnabledState(enabled);
    setArtworkBackdropEnabled(enabled).catch(() => undefined);
  }, []);

  return {
    nowPlayingTrack,
    mediaCardEnabled,
    artworkBackdropEnabled,
    artworkIsDark,
    artworkWashUrl,
    handleChangeMediaCardEnabled,
    handleChangeArtworkBackdropEnabled,
  };
}
