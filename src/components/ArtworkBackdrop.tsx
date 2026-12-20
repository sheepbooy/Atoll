// Artwork backdrop for the expanded island: the full-bleed album art that
// rides the native window resize toward the compact media thumb. Extracted
// verbatim from App.tsx.
import type { CSSProperties } from "react";
import type { NowPlayingTrack } from "../tauri";
import type { ArtworkBackdropOrigin } from "../appTypes";

interface ArtworkBackdropProps {
  nowPlayingTrack: NowPlayingTrack;
  artworkBackdropOrigin: ArtworkBackdropOrigin | null;
  artworkBackdropRevealed: boolean;
  artworkBackdropExitFade: boolean;
  artworkIsDark: boolean;
  artworkWashUrl?: string | null;
}

export function ArtworkBackdrop({
  nowPlayingTrack,
  artworkBackdropOrigin,
  artworkBackdropRevealed,
  artworkBackdropExitFade,
  artworkIsDark,
  artworkWashUrl,
}: ArtworkBackdropProps) {
  const bgUrl = artworkWashUrl ?? `data:image/jpeg;base64,${nowPlayingTrack.artworkBase64}`;
  return (
    <div
      className={`island-artwork-backdrop${artworkBackdropOrigin ? " has-origin" : ""}${
        artworkBackdropRevealed ? " is-revealed" : ""
      }${artworkBackdropExitFade ? " is-exit-fade" : ""}${artworkIsDark ? " is-dark-art" : ""}${
        artworkWashUrl ? " is-prebaked" : ""
      }`}
      style={
        artworkBackdropOrigin
          ? ({
              // Transform ratios relative to the live window: as the native
              // window shrinks during collapse, translate3d(%) + scale() ride
              // on the GPU compositor without mutating layout geometry.
              "--ab-tx": `${(artworkBackdropOrigin.x / artworkBackdropOrigin.winW) * 100}%`,
              "--ab-ty": `${(artworkBackdropOrigin.y / artworkBackdropOrigin.winH) * 100}%`,
              "--ab-sx": `${artworkBackdropOrigin.w / artworkBackdropOrigin.winW}`,
              "--ab-sy": `${artworkBackdropOrigin.h / artworkBackdropOrigin.winH}`,
            } as CSSProperties)
          : undefined
      }
      aria-hidden
    >
      <div className="island-artwork-backdrop-scale">
        <div
          className="island-artwork-backdrop-img"
          style={{
            backgroundImage: `url(${bgUrl})`,
          }}
        />
        {!artworkWashUrl ? (
          <div
            className="island-artwork-backdrop-ghost"
            style={{
              backgroundImage: `url(data:image/jpeg;base64,${nowPlayingTrack.artworkBase64})`,
            }}
          />
        ) : null}
        <div className="island-artwork-backdrop-scrim" />
      </div>
    </div>
  );
}
