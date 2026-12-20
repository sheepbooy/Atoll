import {
  AGENT_ACCENT,
} from "./AgentMascot";
import { AGENT_CATALOG_BY_KEY } from "./agentCatalog";
import {
  type AgentKind,
} from "./appTypes";

export const agentLabels: Record<AgentKind, string> = {
  claude: AGENT_CATALOG_BY_KEY.claude.label,
  codex: AGENT_CATALOG_BY_KEY.codex.label,
  cursor: AGENT_CATALOG_BY_KEY.cursor.label,
  zcode: AGENT_CATALOG_BY_KEY.zcode.label,
  gemini: AGENT_CATALOG_BY_KEY.gemini.label,
  antigravity: AGENT_CATALOG_BY_KEY.antigravity.label,
  opencode: AGENT_CATALOG_BY_KEY.opencode.label,
  dsh: AGENT_CATALOG_BY_KEY.dsh.label,
  pi: AGENT_CATALOG_BY_KEY.pi.label,
  other: "Agent",
};

export const agentTone: Record<AgentKind, string> = {
  claude: AGENT_CATALOG_BY_KEY.claude.tone,
  codex: AGENT_CATALOG_BY_KEY.codex.tone,
  cursor: AGENT_CATALOG_BY_KEY.cursor.tone,
  zcode: AGENT_CATALOG_BY_KEY.zcode.tone,
  gemini: AGENT_CATALOG_BY_KEY.gemini.tone,
  antigravity: AGENT_CATALOG_BY_KEY.antigravity.tone,
  opencode: AGENT_CATALOG_BY_KEY.opencode.tone,
  dsh: AGENT_CATALOG_BY_KEY.dsh.tone,
  pi: AGENT_CATALOG_BY_KEY.pi.tone,
  other: "neutral",
};

export const agentSortRank: Record<AgentKind, number> = {
  claude: AGENT_CATALOG_BY_KEY.claude.sortRank,
  codex: AGENT_CATALOG_BY_KEY.codex.sortRank,
  cursor: AGENT_CATALOG_BY_KEY.cursor.sortRank,
  zcode: AGENT_CATALOG_BY_KEY.zcode.sortRank,
  gemini: AGENT_CATALOG_BY_KEY.gemini.sortRank,
  antigravity: AGENT_CATALOG_BY_KEY.antigravity.sortRank,
  opencode: AGENT_CATALOG_BY_KEY.opencode.sortRank,
  dsh: AGENT_CATALOG_BY_KEY.dsh.sortRank,
  pi: AGENT_CATALOG_BY_KEY.pi.sortRank,
  other: 3,
};

export const agentMascotAccent = (agent: AgentKind) => AGENT_ACCENT[agent]?.accent;
export const agentMascotDark = (agent: AgentKind) => AGENT_ACCENT[agent]?.accentDark;

export const PANEL_GLOW: Record<AgentKind, string> = {
  claude: AGENT_CATALOG_BY_KEY.claude.glow,
  codex: AGENT_CATALOG_BY_KEY.codex.glow,
  cursor: AGENT_CATALOG_BY_KEY.cursor.glow,
  zcode: AGENT_CATALOG_BY_KEY.zcode.glow,
  antigravity: AGENT_CATALOG_BY_KEY.antigravity.glow,
  gemini: AGENT_CATALOG_BY_KEY.gemini.glow,
  opencode: AGENT_CATALOG_BY_KEY.opencode.glow,
  dsh: AGENT_CATALOG_BY_KEY.dsh.glow,
  pi: AGENT_CATALOG_BY_KEY.pi.glow,
  other: "rgba(201, 188, 255, 0.16)",
};
