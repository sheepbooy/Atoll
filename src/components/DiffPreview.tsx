import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight, FileDiff } from "lucide-react";
import { useTranslation } from "react-i18next";

export type DiffLineKind = "add" | "del" | "ctx" | "hunk";

export interface DiffLine {
  kind: DiffLineKind;
  text: string;
}

export interface ToolDiffModel {
  filePath?: string;
  added: number;
  removed: number;
  lines: DiffLine[];
  truncated: boolean;
}

const MAX_DIFF_LINES = 400;
const MAX_LCS_CELLS = 160_000;
const COLLAPSED_PREVIEW_LINES = 6;

function computeLineDiff(before: string, after: string): DiffLine[] {
  const a = before === "" ? [] : before.split("\n");
  const b = after === "" ? [] : after.split("\n");

  if (a.length * b.length > MAX_LCS_CELLS) {
    return [
      ...a.slice(0, MAX_DIFF_LINES / 2).map((text): DiffLine => ({ kind: "del", text })),
      ...b.slice(0, MAX_DIFF_LINES / 2).map((text): DiffLine => ({ kind: "add", text })),
    ];
  }

  const m = a.length;
  const n = b.length;
  const dp: Uint16Array[] = Array.from({ length: m + 1 }, () => new Uint16Array(n + 1));
  for (let i = m - 1; i >= 0; i -= 1) {
    for (let j = n - 1; j >= 0; j -= 1) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }

  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      out.push({ kind: "ctx", text: a[i] });
      i += 1;
      j += 1;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      out.push({ kind: "del", text: a[i] });
      i += 1;
    } else {
      out.push({ kind: "add", text: b[j] });
      j += 1;
    }
  }
  while (i < m) {
    out.push({ kind: "del", text: a[i] });
    i += 1;
  }
  while (j < n) {
    out.push({ kind: "add", text: b[j] });
    j += 1;
  }
  return out;
}

function parseUnifiedPatch(patch: string): DiffLine[] {
  const lines: DiffLine[] = [];
  for (const raw of patch.split("\n")) {
    if (raw.startsWith("@@") || raw.startsWith("***")) {
      lines.push({ kind: "hunk", text: raw });
    } else if (raw.startsWith("+") && !raw.startsWith("+++")) {
      lines.push({ kind: "add", text: raw.slice(1) });
    } else if (raw.startsWith("-") && !raw.startsWith("---")) {
      lines.push({ kind: "del", text: raw.slice(1) });
    } else if (raw.startsWith(" ")) {
      lines.push({ kind: "ctx", text: raw.slice(1) });
    }
  }
  return lines;
}

function finalizeLines(rawLines: DiffLine[], filePath?: string): ToolDiffModel | null {
  if (rawLines.length === 0) return null;
  let added = 0;
  let removed = 0;
  for (const line of rawLines) {
    if (line.kind === "add") added += 1;
    else if (line.kind === "del") removed += 1;
  }
  const truncated = rawLines.length > MAX_DIFF_LINES;
  return {
    filePath,
    added,
    removed,
    lines: truncated ? rawLines.slice(0, MAX_DIFF_LINES) : rawLines,
    truncated,
  };
}

export function extractToolDiff(toolName: string | undefined, toolInput: unknown): ToolDiffModel | null {
  if (!toolInput || typeof toolInput !== "object") return null;
  const input = toolInput as Record<string, unknown>;
  const name = (toolName ?? "").toLowerCase();
  const filePath =
    typeof input.file_path === "string"
      ? input.file_path
      : typeof input.path === "string"
        ? input.path
        : typeof input.filePath === "string"
          ? input.filePath
          : undefined;

  if (
    name === "apply_patch" ||
    typeof input.patch === "string" ||
    (typeof input.command === "string" && input.command.includes("@@"))
  ) {
    const patchText =
      typeof input.patch === "string"
        ? input.patch
        : typeof input.input === "string"
          ? input.input
          : typeof input.command === "string"
            ? input.command
            : "";
    if (!patchText) return null;
    return finalizeLines(parseUnifiedPatch(patchText), filePath);
  }

  if (Array.isArray(input.edits)) {
    const lines: DiffLine[] = [];
    for (let idx = 0; idx < input.edits.length; idx += 1) {
      const edit = input.edits[idx] as Record<string, unknown>;
      if (!edit || typeof edit !== "object") continue;
      const before =
        typeof edit.old_string === "string"
          ? edit.old_string
          : typeof edit.oldText === "string"
            ? edit.oldText
            : null;
      const after =
        typeof edit.new_string === "string"
          ? edit.new_string
          : typeof edit.newText === "string"
            ? edit.newText
            : null;
      if (before === null && after === null) continue;
      if (input.edits.length > 1) {
        lines.push({ kind: "hunk", text: `Edit #${idx + 1}` });
      }
      lines.push(...computeLineDiff(before ?? "", after ?? ""));
    }
    return finalizeLines(lines, filePath);
  }

  const oldStr =
    typeof input.old_string === "string"
      ? input.old_string
      : typeof input.oldText === "string"
        ? input.oldText
        : typeof input.target === "string"
          ? input.target
          : null;
  const newStr =
    typeof input.new_string === "string"
      ? input.new_string
      : typeof input.newText === "string"
        ? input.newText
        : typeof input.replacement === "string"
          ? input.replacement
          : null;
  if (oldStr !== null || newStr !== null) {
    return finalizeLines(computeLineDiff(oldStr ?? "", newStr ?? ""), filePath);
  }

  if (
    (name === "write" || name === "write_file" || name === "create_file") &&
    typeof input.content === "string"
  ) {
    const lines = input.content
      .split("\n")
      .map((text): DiffLine => ({ kind: "add", text }));
    return finalizeLines(lines, filePath);
  }

  return null;
}

export function DiffPreview({
  toolName,
  toolInput,
}: {
  toolName?: string;
  toolInput?: unknown;
}) {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(false);
  const diff = useMemo(() => extractToolDiff(toolName, toolInput), [toolName, toolInput]);

  if (!diff) return null;

  const canExpand = diff.lines.length > COLLAPSED_PREVIEW_LINES;
  const visibleLines = expanded ? diff.lines : diff.lines.slice(0, COLLAPSED_PREVIEW_LINES);

  return (
    <div className={`diff-preview${expanded ? " is-expanded" : ""}`} data-no-drag>
      <button
        type="button"
        className="diff-preview-header"
        onClick={() => canExpand && setExpanded((prev) => !prev)}
        disabled={!canExpand}
        aria-expanded={canExpand ? expanded : undefined}
      >
        <span className="diff-preview-title">
          {canExpand ? (
            expanded ? (
              <ChevronDown size={11} />
            ) : (
              <ChevronRight size={11} />
            )
          ) : (
            <FileDiff size={11} />
          )}
          <span>{t("approval.diffPreview")}</span>
        </span>
        <span className="diff-preview-counts">
          {diff.added > 0 ? <span className="diff-stat-add">+{diff.added}</span> : null}
          {diff.removed > 0 ? <span className="diff-stat-del">-{diff.removed}</span> : null}
        </span>
      </button>
      <div className="diff-preview-body" role="region" aria-label={t("approval.diffPreview")}>
        {visibleLines.map((line, index) => (
          <div key={index} className={`diff-line is-${line.kind}`}>
            <span className="diff-gutter" aria-hidden="true">
              {line.kind === "add" ? "+" : line.kind === "del" ? "-" : line.kind === "hunk" ? "@" : " "}
            </span>
            <span className="diff-text">{line.text || " "}</span>
          </div>
        ))}
        {!expanded && canExpand ? (
          <div className="diff-more">
            {t("approval.diffMoreLines", { count: diff.lines.length - COLLAPSED_PREVIEW_LINES })}
          </div>
        ) : null}
        {expanded && diff.truncated ? (
          <div className="diff-more">{t("approval.diffTruncated")}</div>
        ) : null}
      </div>
    </div>
  );
}
