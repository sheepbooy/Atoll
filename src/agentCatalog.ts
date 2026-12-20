import type { AgentKind } from "./appTypes";

export interface AgentCatalogMeta {
  key: AgentKind;
  label: string;
  fullLabel: string;
  tone: string;
  sortRank: number;
  glow: string;
  supportsBlockingApproval: boolean;
  supportsUpdatedInput: boolean;
  followupMode: "cli" | "copy";
  macOnly?: boolean;
}

export const AGENT_CATALOG: AgentCatalogMeta[] = [
  {
    key: "claude",
    label: "Claude",
    fullLabel: "Claude Code",
    tone: "coral",
    sortRank: 0,
    glow: "rgba(255, 129, 117, 0.18)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: true,
    followupMode: "cli",
  },
  {
    key: "codex",
    label: "Codex",
    fullLabel: "Codex",
    tone: "cyan",
    sortRank: 1,
    glow: "rgba(97, 216, 247, 0.18)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: true,
    followupMode: "cli",
  },
  {
    key: "cursor",
    label: "Cursor",
    fullLabel: "Cursor",
    tone: "violet",
    sortRank: 2,
    glow: "rgba(167, 139, 250, 0.18)",
    supportsBlockingApproval: false,
    supportsUpdatedInput: true,
    followupMode: "copy",
  },
  {
    key: "zcode",
    label: "ZCode",
    fullLabel: "ZCode",
    tone: "sky",
    sortRank: 2,
    glow: "rgba(56, 189, 248, 0.18)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: true,
    followupMode: "copy",
  },
  {
    key: "gemini",
    label: "Gemini",
    fullLabel: "Gemini CLI",
    tone: "lime",
    sortRank: 2,
    glow: "rgba(178, 229, 120, 0.18)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: true,
    followupMode: "copy",
  },
  {
    key: "antigravity",
    label: "Antigravity",
    fullLabel: "Antigravity",
    tone: "purple",
    sortRank: 2,
    glow: "rgba(147, 131, 249, 0.18)",
    supportsBlockingApproval: false,
    supportsUpdatedInput: false,
    followupMode: "copy",
    macOnly: true,
  },
  {
    key: "opencode",
    label: "OpenCode",
    fullLabel: "OpenCode",
    tone: "teal",
    sortRank: 2,
    glow: "rgba(112, 216, 200, 0.15)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: false,
    followupMode: "copy",
  },
  {
    key: "dsh",
    label: "DSH",
    fullLabel: "DeepSeek Harness",
    tone: "sky",
    sortRank: 2,
    glow: "rgba(77, 107, 254, 0.20)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: false,
    followupMode: "copy",
  },
  {
    key: "pi",
    label: "Pi",
    fullLabel: "Pi",
    tone: "blue",
    sortRank: 2,
    glow: "rgba(77, 154, 191, 0.18)",
    supportsBlockingApproval: true,
    supportsUpdatedInput: false,
    followupMode: "copy",
  },
];

export const AGENT_CATALOG_BY_KEY: Record<string, AgentCatalogMeta> = Object.fromEntries(
  AGENT_CATALOG.map((item) => [item.key, item]),
);

export function agentSupportsUpdatedInput(agent: AgentKind): boolean {
  return Boolean(AGENT_CATALOG_BY_KEY[agent]?.supportsUpdatedInput);
}

export function agentFollowupMode(agent: AgentKind): "cli" | "copy" {
  return AGENT_CATALOG_BY_KEY[agent]?.followupMode ?? "copy";
}
