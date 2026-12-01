#!/usr/bin/env node

import os from "node:os";
import path from "node:path";
import { postToBridge, readBridgeConfig, readStdin } from "./atoll-hook-bridge.mjs";

const permissionTools = new Set(["run_command", "write_file", "edit_file"]);
const observerEvents = new Set(["SessionStart", "PreInvocation", "Stop"]);

function clientFromTranscript(transcriptPath) {
  if (typeof transcriptPath !== "string") return null;
  const absolutePath = transcriptPath.startsWith("~/")
    ? path.join(os.homedir(), transcriptPath.slice(2))
    : transcriptPath;
  if (!path.isAbsolute(absolutePath)) return null;
  const [directory, brain] = path.relative(path.join(os.homedir(), ".gemini"), absolutePath).split(path.sep);
  if (brain !== "brain") return null;
  if (directory === "antigravity") return "app";
  if (directory === "antigravity-cli") return "cli";
  return null;
}

function bridgePayload(input, event) {
  const sessionId = input.conversationId;
  const client = clientFromTranscript(input.transcriptPath);
  if (typeof sessionId !== "string" || !sessionId.trim() || sessionId.length > 256 || !client) return null;
  const workspace = Array.isArray(input.workspacePaths) ? input.workspacePaths[0] : null;
  const cwd = [input.cwd, workspace].find((value) => typeof value === "string" && path.isAbsolute(value));
  const payload = {
    hook_event_name: event,
    session_id: sessionId,
    client,
    ...(cwd ? { cwd } : {}),
  };
  if (event !== "PreToolUse") return payload;

  const tool = input.toolCall;
  if (!permissionTools.has(tool?.name)) return null;
  const label = tool.name === "run_command" ? tool.args?.CommandLine : tool.args?.Path;
  if (typeof label !== "string" || !label.trim()) return null;
  return {
    ...payload,
    tool_name: tool.name,
    tool_input: tool.name === "run_command" ? { command: label } : { file_path: label },
    ...(typeof tool.id === "string" ? { tool_use_id: tool.id } : {}),
  };
}

const configuredEvent = process.argv[2];
const fallback = (event) => event === "PreToolUse" || event === "Stop" ? { decision: "allow" } : {};
let response = fallback(configuredEvent);
try {
  const input = JSON.parse((await readStdin(5000)).replace(/^\uFEFF/, ""));
  const event = input?.hookEventName;
  if (configuredEvent && event !== configuredEvent) throw new Error("Unexpected hook event");
  const permission = event === "PreToolUse";
  response = fallback(event);
  if (permission || observerEvents.has(event)) {
    const payload = bridgePayload(input, event);
    const config = readBridgeConfig();
    if (payload && config?.antigravityUrl && typeof config.token === "string" && config.token) {
      const url = new URL(config.antigravityUrl);
      if (url.protocol === "http:" && url.hostname === "127.0.0.1" && url.pathname === "/antigravity/hook") {
        const result = JSON.parse(await postToBridge({
          hookUrl: url.href,
          token: config.token,
          payload: JSON.stringify(payload),
          timeoutMs: permission ? 65_000 : 1_500,
        }));
        if (permission && result?.decision === "deny") {
          response = { decision: "deny", reason: result.reason || "Denied in Atoll." };
        }
      }
    }
  }
} catch {
  // The host still evaluates its own permissions if the bridge is unavailable.
}

process.stdout.write(JSON.stringify(response));
