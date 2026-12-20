import { invoke } from "@tauri-apps/api/core";

import { isTauriRuntime } from "./runtime";
import type {
  ApprovalRule,
  ApprovalRuleDecision,
  ApprovalRuleScope,
} from "./types";

const RULE_DECISIONS: ApprovalRuleDecision[] = ["allow", "deny"];

function normalizeRule(raw: unknown): ApprovalRule {
  const value = (raw ?? {}) as Record<string, unknown>;
  const readString = (key: string, camelKey: string): string => {
    const direct = value[camelKey];
    if (typeof direct === "string") return direct;
    const snake = value[key];
    if (typeof snake === "string") return snake;
    return "";
  };
  const readOptional = (key: string, camelKey: string): string | undefined => {
    const text = readString(key, camelKey);
    return text === "" ? undefined : text;
  };
  const decision = readString("decision", "decision");
  return {
    id: readString("id", "id"),
    name: readString("name", "name"),
    enabled: value.enabled !== false,
    decision: RULE_DECISIONS.includes(decision as ApprovalRuleDecision)
      ? (decision as ApprovalRuleDecision)
      : "allow",
    note: readString("note", "note"),
    agent: readOptional("agent", "agent"),
    tool: readOptional("tool", "tool"),
    pattern: readOptional("pattern", "pattern"),
    projectPath: readOptional("project_path", "projectPath"),
    createdAt: typeof value.createdAt === "number" ? value.createdAt : 0,
    matchCount: typeof value.matchCount === "number" ? value.matchCount : 0,
    lastMatchedAt: typeof value.lastMatchedAt === "number" ? value.lastMatchedAt : null,
    expiresAt:
      typeof value.expiresAt === "number"
        ? value.expiresAt
        : typeof value.expires_at === "number"
          ? value.expires_at
          : null,
  };
}

export function normalizeRules(raw: unknown): ApprovalRule[] {
  if (!Array.isArray(raw)) {
    return [];
  }
  return raw.map(normalizeRule).filter((rule) => rule.id !== "");
}

export async function getApprovalRules(): Promise<ApprovalRule[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return normalizeRules(await invoke<unknown>("get_approval_rules"));
}

/** Replace the whole rule list; the backend validates and persists, and the
 * returned list is the source of truth (mirrors the pricing overrides flow). */
export async function saveApprovalRules(rules: ApprovalRule[]): Promise<ApprovalRule[]> {
  if (!isTauriRuntime()) {
    return rules;
  }
  return normalizeRules(await invoke<unknown>("save_approval_rules", { rules }));
}

export async function createApprovalRuleFromRequest(
  requestId: string,
  scope: ApprovalRuleScope,
  decision: "approved" | "denied",
): Promise<ApprovalRule[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return normalizeRules(
    await invoke<unknown>("create_approval_rule_from_request", {
      id: requestId,
      scope,
      decision,
    }),
  );
}

export async function getRiskGuardEnabled(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return true;
  }
  return invoke<boolean>("get_risk_guard_enabled");
}

export async function setRiskGuardEnabled(enabled: boolean): Promise<boolean> {
  if (!isTauriRuntime()) {
    return enabled;
  }
  return invoke<boolean>("set_risk_guard_enabled", { enabled });
}

export interface RulePresetInfo {
  id: string;
  name: string;
  description: string;
  ruleCount: number;
}

export interface RuleTestInput {
  agent: string;
  toolName: string;
  command: string;
  cwd: string;
}

export interface RuleTestResult {
  matchedRule: ApprovalRule | null;
  decision: ApprovalRuleDecision | null;
  blockedByRiskGuard: boolean;
  riskLevel: "danger" | "caution" | null;
  source: "user" | "project" | null;
}

export interface ProjectRulesStatus {
  projectRoot: string;
  rulesPath: string;
  sha256: string;
  trusted: boolean;
  tampered: boolean;
  allowCount: number;
  denyCount: number;
}

export async function getRulePresets(): Promise<RulePresetInfo[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<RulePresetInfo[]>("get_rule_presets");
}

export async function applyRulePreset(presetId: string): Promise<ApprovalRule[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return normalizeRules(await invoke<unknown>("apply_rule_preset", { presetId }));
}

export async function testApprovalRuleMatch(input: RuleTestInput): Promise<RuleTestResult> {
  if (!isTauriRuntime()) {
    return {
      matchedRule: null,
      decision: null,
      blockedByRiskGuard: false,
      riskLevel: null,
      source: null,
    };
  }
  return invoke<RuleTestResult>("test_approval_rule_match", { input });
}

export async function exportApprovalRulesJson(): Promise<string> {
  if (!isTauriRuntime()) {
    return JSON.stringify({ version: 1, rules: [] }, null, 2);
  }
  return invoke<string>("export_approval_rules_json");
}

export async function importApprovalRulesJson(
  rawJson: string,
  merge: boolean,
): Promise<ApprovalRule[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return normalizeRules(
    await invoke<unknown>("import_approval_rules_json", { rawJson, merge }),
  );
}

export async function listProjectRulesStatus(): Promise<ProjectRulesStatus[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<ProjectRulesStatus[]>("list_project_rules_status");
}

export async function trustProjectRules(projectRoot: string): Promise<ProjectRulesStatus | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<ProjectRulesStatus>("trust_project_rules", { projectRoot });
}

export async function revokeProjectRules(projectRoot: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invoke("revoke_project_rules", { projectRoot });
}
