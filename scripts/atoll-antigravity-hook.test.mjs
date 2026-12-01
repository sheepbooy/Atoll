import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import http from "node:http";
import { test } from "node:test";

// Redirect only the bridge-config read, so subprocesses never use the real
// user's settings or credentials.
const fixture = new URL(`data:text/javascript,${encodeURIComponent(`
  import fs from "node:fs";
  const read = fs.readFileSync;
  fs.readFileSync = (file, ...args) => typeof file === "string" && file.endsWith("/Atoll/bridge.json")
    ? process.env.ATOLL_TEST_BRIDGE_CONFIG
    : read(file, ...args);
`)}`).href;

async function runHook(payload, bridgeConfig, event = payload.hookEventName) {
  const child = spawn(process.execPath, [
    "--import", fixture, "scripts/atoll-antigravity-hook.mjs", event,
  ], {
    env: { ...process.env, ATOLL_TEST_BRIDGE_CONFIG: JSON.stringify(bridgeConfig) },
    stdio: ["pipe", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
  child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
  child.stdin.end(typeof payload === "string" ? payload : JSON.stringify(payload));
  const code = await new Promise((resolve, reject) => {
    child.once("close", resolve);
    child.once("error", reject);
  });
  assert.equal(code, 0, stderr);
  assert.equal(stderr, "");
  return JSON.parse(stdout);
}

const permission = {
  hookEventName: "PreToolUse",
  cwd: "",
  workspacePaths: ["/test/project", "/private/other"],
  transcriptPath: "~/.gemini/antigravity/brain/session-a/.system_generated/logs/transcript.jsonl",
  conversationId: "session-a",
  lastUserInput: "private prompt",
  toolCall: {
    name: "run_command",
    id: "tool-a",
    args: { CommandLine: "printf atoll", toolSummary: "private summary", BypassSandbox: true },
  },
};

test("the shim forwards minimal App and CLI events and keeps native permission checks", async () => {
  const received = [];
  const server = http.createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const payload = JSON.parse(Buffer.concat(chunks));
    received.push({ method: request.method, url: request.url, token: request.headers["x-atoll-hook-token"], payload });
    response.setHeader("content-type", "application/json");
    response.end(JSON.stringify(payload.client === "app"
      ? { decision: "deny", reason: "Denied from Atoll", overwrite: { ignored: true } }
      : { decision: "auto_approve" }));
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const config = { antigravityUrl: `http://127.0.0.1:${server.address().port}/antigravity/hook`, token: "test-token" };
  try {
    const cliTranscript = permission.transcriptPath.replace("/antigravity/", "/antigravity-cli/");
    const [app, cli] = await Promise.all([
      runHook(permission, config),
      runHook({
        ...permission,
        conversationId: "session-b",
        transcriptPath: cliTranscript,
        toolCall: { id: "tool-b", name: "write_file", args: { Path: "/test/project/file", Content: "private body" } },
      }, config),
    ]);
    assert.deepEqual(app, { decision: "deny", reason: "Denied from Atoll" });
    assert.deepEqual(cli, { decision: "allow" });
    assert.deepEqual(await runHook({ ...permission, hookEventName: "Stop" }, config), { decision: "allow" });
    assert.deepEqual(await runHook({ ...permission, hookEventName: "PreInvocation" }, config), {});
    assert.deepEqual(await runHook({ ...permission, toolCall: { name: "read_file" } }, config), { decision: "allow" });
    assert.deepEqual(await runHook({
      ...permission,
      transcriptPath: permission.transcriptPath.replace("/antigravity/", "/antigravity-ide/"),
    }, config), { decision: "allow" });

    assert.equal(received.length, 4);
    for (const entry of received) {
      assert.equal(entry.method, "POST");
      assert.equal(entry.url, "/antigravity/hook");
      assert.equal(entry.token, "test-token");
    }
    assert.deepEqual(received.find(({ payload }) => payload.tool_use_id === "tool-a").payload, {
      hook_event_name: "PreToolUse", session_id: "session-a", client: "app", cwd: "/test/project",
      tool_name: "run_command", tool_input: { command: "printf atoll" }, tool_use_id: "tool-a",
    });
    assert.deepEqual(received.find(({ payload }) => payload.tool_use_id === "tool-b").payload, {
      hook_event_name: "PreToolUse", session_id: "session-b", client: "cli", cwd: "/test/project",
      tool_name: "write_file", tool_input: { file_path: "/test/project/file" }, tool_use_id: "tool-b",
    });
    for (const event of ["Stop", "PreInvocation"]) {
      assert.deepEqual(received.find(({ payload }) => payload.hook_event_name === event).payload, {
        hook_event_name: event, session_id: "session-a", client: "app", cwd: "/test/project",
      });
    }
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
  assert.deepEqual(await runHook(permission, config), { decision: "allow" });
});

test("missing bridge and malformed input return safe host responses", async () => {
  assert.deepEqual(await runHook(permission, {}), { decision: "allow" });
  assert.deepEqual(await runHook("{", {}, "PreToolUse"), { decision: "allow" });
  assert.deepEqual(await runHook("{", {}, "Stop"), { decision: "allow" });
  assert.deepEqual(await runHook("{", {}, "SessionStart"), {});
});
