import { useMascotMotion, type MascotMotionProps } from "./mascotMotion";
import type { ClawdMood } from "./ClawdMascot";
import { brandMascotViewBox, MascotExtras, MascotShadow, mascotSizeStyle } from "./mascotShared";
import { AntigravityOfficialMark } from "./officialMarks";

interface AntigravityMascotProps extends MascotMotionProps {
  mood: ClawdMood;
  size?: number;
  className?: string;
  accent?: string;
  accentDark?: string;
  animated?: boolean;
}

export function AntigravityMascot({
  mood,
  size,
  className,
  accent,
  accentDark,
  animated = true,
  ...motionProps
}: AntigravityMascotProps) {
  const motion = useMascotMotion({ mood, animated, size, character: "antigravity", ...motionProps });
  const extras =
    mood === "dead"
      ? { sparkle: "#b0b8bc", sweat: "#9aa0a4" }
      : mood === "worried"
        ? { sparkle: "#e5f4ff", sweat: "#9cc8e8" }
        : {
            sparkle: accent || "#ffe98a",
            sweat: accentDark || accent || "#3186FF",
          };

  return (
    <span
      ref={motion.ref}
      className={`antigravity is-${mood} ${motion.motionClassName}${animated ? "" : " is-static"}${className ? ` ${className}` : ""}`}
      style={{ ...mascotSizeStyle(size), ...motion.motionStyle }}
      aria-hidden="true"
    >
      <svg
        className="antigravity-svg"
        width="100%"
        height="100%"
        viewBox={brandMascotViewBox(size, "antigravity")}
        preserveAspectRatio="xMidYMid meet"
      >
        <MascotShadow className="antigravity-shadow" />

        <g className="antigravity-body" data-part="body">
          <AntigravityOfficialMark
            mood={mood}
            accent={accent}
            accentDark={accentDark}
            className="antigravity-mark"
          />
        </g>
        <g className="mascot-extras">
          <MascotExtras
            mood={mood}
            classPrefix="antigravity"
            heartFill={extras.sparkle}
            sparkle={extras.sparkle}
            sweat={extras.sweat}
          />
        </g>
      </svg>
    </span>
  );
}
