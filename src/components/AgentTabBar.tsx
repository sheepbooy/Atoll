import {
  CSSProperties,
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import {
  useTranslation,
} from "react-i18next";
import {
  AgentMascot,
} from "../AgentMascot";
import {
  type ClawdMood,
} from "../ClawdMascot";
import {
  type AgentKind,
} from "../appTypes";
import {
  agentLabels,
  agentTone,
  agentMascotAccent,
  agentMascotDark,
} from "../agents";

export interface AgentTabBarProps {
  agents: AgentKind[];
  selectedAgent: AgentKind | null;
  pendingCountByAgent: Record<AgentKind, number>;
  showTabs: boolean;
  compact?: boolean;
  online: boolean;
  onSelectAgent: (agent: AgentKind) => void;
}

export function AgentTabBar({
  agents,
  selectedAgent,
  pendingCountByAgent,
  showTabs,
  compact = false,
  online,
  onSelectAgent,
}: AgentTabBarProps) {
  const { t } = useTranslation();
  const barRef = useRef<HTMLDivElement>(null);
  const tabRefs = useRef<Partial<Record<AgentKind, HTMLButtonElement | null>>>({});
  const [indicator, setIndicator] = useState<{
    x: number;
    y: number;
    width: number;
    height: number;
  } | null>(null);

  const active = agents.length > 0 ? (selectedAgent ?? agents[0]) : null;
  const agentsKey = agents.join(",");
  const pendingKey = agents.map((agent) => pendingCountByAgent[agent] ?? 0).join(",");

  const measureIndicator = useCallback(() => {
    if (!showTabs || !active) {
      setIndicator(null);
      return;
    }
    const activeEl = tabRefs.current[active];
    if (!activeEl || activeEl.offsetWidth <= 0 || activeEl.offsetHeight <= 0) {
      setIndicator(null);
      return;
    }
    const next = {
      x: activeEl.offsetLeft,
      y: activeEl.offsetTop,
      width: activeEl.offsetWidth,
      height: activeEl.offsetHeight,
    };
    const strip = barRef.current;
    if (strip && strip.clientWidth > 0) {
      if (next.x < strip.scrollLeft) strip.scrollLeft = next.x;
      else if (next.x + next.width > strip.scrollLeft + strip.clientWidth) {
        strip.scrollLeft = next.x + next.width - strip.clientWidth;
      }
    }
    setIndicator((prev) =>
      prev &&
      prev.x === next.x &&
      prev.y === next.y &&
      prev.width === next.width &&
      prev.height === next.height
        ? prev
        : next,
    );
  }, [active, showTabs]);

  useLayoutEffect(() => {
    measureIndicator();
  }, [measureIndicator, compact, agentsKey, pendingKey]);

  useLayoutEffect(() => {
    const bar = barRef.current;
    if (!showTabs || !bar || typeof ResizeObserver === "undefined") {
      return;
    }
    const observer = new ResizeObserver(() => measureIndicator());
    observer.observe(bar);
    return () => observer.disconnect();
  }, [measureIndicator, showTabs]);

  if (agents.length === 0 || !active) {
    return (
      <span className="agent-tabs-empty">
        {online ? t("header.listeningForAgents") : t("header.offline")}
      </span>
    );
  }

  if (!showTabs) {
    const pending = pendingCountByAgent[active] ?? 0;
    const mood: ClawdMood = pending > 0 ? "alert" : "calm";
    return (
      <span className={`agent-tab is-static ${agentTone[active]}${compact ? " is-compact" : ""}`} data-no-drag>
        <AgentMascot
          agent={active}
          instanceKey={active}
          feedbackScope="agent"
          mood={mood}
          accent={agentMascotAccent(active)}
          accentDark={agentMascotDark(active)}
          size={compact ? 14 : 16}
        />
        {!compact ? <span>{agentLabels[active]}</span> : null}
        {pending > 0 ? <span className="agent-tab-pending">{pending}</span> : null}
      </span>
    );
  }

  return (
    <div
      ref={barRef}
      className={`agent-tabbar${compact ? " is-compact" : ""}${indicator ? " has-indicator" : ""}`}
      data-no-drag
    >
      {indicator ? (
        <span
          className={`agent-tab-indicator ${agentTone[active]}`}
          aria-hidden="true"
          style={
            {
              width: `${indicator.width}px`,
              height: `${indicator.height}px`,
              transform: `translate3d(${indicator.x}px, ${indicator.y}px, 0)`,
            } as CSSProperties
          }
        />
      ) : null}
      {agents.map((agent) => {
        const pending = pendingCountByAgent[agent] ?? 0;
        const isActive = agent === active;
        const mood: ClawdMood = pending > 0 ? "alert" : "calm";
        return (
          <button
            key={agent}
            ref={(el) => {
              tabRefs.current[agent] = el;
            }}
            type="button"
            className={`agent-tab ${isActive ? "is-active" : ""} ${agentTone[agent]}${compact ? " is-compact" : ""}`}
            onClick={() => onSelectAgent(agent)}
            aria-label={agentLabels[agent]}
            title={agentLabels[agent]}
          >
            <AgentMascot
              agent={agent}
              instanceKey={agent}
              feedbackScope="agent"
              mood={mood}
              accent={agentMascotAccent(agent)}
              accentDark={agentMascotDark(agent)}
              size={compact ? 14 : 16}
            />
            {!compact ? <span className="agent-tab-label">{agentLabels[agent]}</span> : null}
            {pending > 0 ? <span className="agent-tab-pending">{pending}</span> : null}
          </button>
        );
      })}
    </div>
  );
}
