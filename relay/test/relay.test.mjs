import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { timingSafeEqual as nodeTimingSafeEqual } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, before, describe, it } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const RELAY_DIR = path.resolve(__dirname, "..");
const ENTRY_TS = path.join(RELAY_DIR, "src", "index.ts");
const ESBUILD_BIN = path.join(
  RELAY_DIR,
  "node_modules",
  ".bin",
  process.platform === "win32" ? "esbuild.cmd" : "esbuild",
);

const VALID_TOKEN = "a".repeat(48);
const WRONG_TOKEN = "b".repeat(48);
const SHORT_TOKEN = "short-token";

let tempDir;
let workerMod;
let origTimingSafeEqual;
let origWebSocketPair;
let origWsReqRespPair;

class MockWebSocket {
  static OPEN = 1;
  static CLOSED = 3;

  constructor(readyState = 1) {
    this.readyState = readyState;
    this.sent = [];
    this.closed = null;
    this.attachment = null;
    this.throwOnSend = false;
    this.peer = null;
  }

  send(data) {
    if (this.throwOnSend) {
      throw new Error("Simulated send failure");
    }
    if (this.readyState !== 1) {
      throw new Error("WebSocket is not open");
    }
    this.sent.push(data);
  }

  close(code = 1000, reason = "") {
    if (this.closed) return;
    this.closed = { code, reason };
    this.readyState = 3;
  }

  serializeAttachment(val) {
    this.attachment = structuredClone(val);
  }

  deserializeAttachment() {
    return this.attachment === null ? null : structuredClone(this.attachment);
  }
}

class MockWebSocketPair {
  constructor() {
    const client = new MockWebSocket(1);
    const server = new MockWebSocket(1);
    client.peer = server;
    server.peer = client;
    this[0] = client;
    this[1] = server;
  }
}

class MockWebSocketRequestResponsePair {
  constructor(request, response) {
    this.request = request;
    this.response = response;
  }
}

class MockDurableObjectState {
  constructor() {
    this.sockets = [];
    this.tagsMap = new Map();
    this.autoResponsePair = null;
    this.alarmAt = null;
    this.storage = {
      setAlarm: async (ts) => {
        this.alarmAt = ts;
      },
      getAlarm: async () => this.alarmAt,
    };
  }

  setWebSocketAutoResponse(pair) {
    this.autoResponsePair = pair;
  }

  acceptWebSocket(ws, tags = []) {
    if (!this.sockets.includes(ws)) {
      this.sockets.push(ws);
    }
    this.tagsMap.set(ws, [...tags]);
  }

  getWebSockets(tag) {
    if (!tag) return [...this.sockets];
    return this.sockets.filter((ws) => (this.tagsMap.get(ws) || []).includes(tag));
  }

  getTags(ws) {
    return this.tagsMap.get(ws) || [];
  }

  removeSocket(ws) {
    this.sockets = this.sockets.filter((s) => s !== ws);
  }
}

class MockResponse {
  constructor(body, init = {}) {
    this.status = init.status ?? 200;
    this.headers = new Headers(init.headers ?? {});
    this.webSocket = init.webSocket ?? null;
    this.body = body;
  }

  async text() {
    if (this.body === null || this.body === undefined) return "";
    if (typeof this.body === "string") return this.body;
    return new TextDecoder().decode(this.body);
  }

  async json() {
    return JSON.parse(await this.text());
  }

  async arrayBuffer() {
    if (this.body === null || this.body === undefined) return new ArrayBuffer(0);
    if (this.body instanceof Uint8Array) {
      return this.body.buffer.slice(this.body.byteOffset, this.body.byteOffset + this.body.byteLength);
    }
    return new TextEncoder().encode(String(this.body)).buffer;
  }
}

function createHarness(...args) {
  const relayToken = args.length === 0 ? VALID_TOKEN : args[0];
  const rooms = new Map();
  const env = {
    RELAY_TOKEN: relayToken,
    RELAY_ROOM: {
      idFromName(name) {
        return name;
      },
      get(id) {
        if (!rooms.has(id)) {
          const state = new MockDurableObjectState();
          const room = new workerMod.RelayRoom(state, env);
          rooms.set(id, { state, room });
        }
        const { room } = rooms.get(id);
        return {
          fetch: (req) => room.fetch(req),
        };
      },
    },
  };

  const fetchWorker = (req) => workerMod.default.fetch(req, env);
  const getRoom = (roomId = "default") => rooms.get(roomId);
  return { env, rooms, fetchWorker, getRoom };
}

function wsHeaders(extra = {}) {
  return {
    upgrade: "WebSocket",
    connection: "keep-alive, Upgrade",
    "sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==",
    "sec-websocket-version": "13",
    ...extra,
  };
}

function respondToLastTunnelRequest(room, state, agentWs, responseBuilder) {
  const raw = agentWs.sent[agentWs.sent.length - 1];
  assert.ok(raw, "Expected agent to receive a tunneled request");
  const msg = JSON.parse(raw);
  const resp = responseBuilder(msg);
  return room.webSocketMessage(
    agentWs,
    JSON.stringify({ type: "http_response", id: msg.id, ...resp }),
  );
}

before(async () => {
  // Node.js lacks Workers' crypto.subtle.timingSafeEqual and WebSocketPair globals.
  origTimingSafeEqual = crypto.subtle.timingSafeEqual;
  Object.defineProperty(crypto.subtle, "timingSafeEqual", {
    configurable: true,
    value: (a, b) => {
      const viewA = ArrayBuffer.isView(a)
        ? new Uint8Array(a.buffer, a.byteOffset, a.byteLength)
        : new Uint8Array(a);
      const viewB = ArrayBuffer.isView(b)
        ? new Uint8Array(b.buffer, b.byteOffset, b.byteLength)
        : new Uint8Array(b);
      if (viewA.byteLength !== viewB.byteLength) {
        throw new TypeError("Input buffers must have the same byte length");
      }
      return nodeTimingSafeEqual(viewA, viewB);
    },
  });

  origWebSocketPair = globalThis.WebSocketPair;
  origWsReqRespPair = globalThis.WebSocketRequestResponsePair;
  globalThis.WebSocketPair = MockWebSocketPair;
  globalThis.WebSocketRequestResponsePair = MockWebSocketRequestResponsePair;

  tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "leash-relay-test-"));
  const outFile = path.join(tempDir, "worker.mjs");
  const esbuildArgs = [
    ENTRY_TS,
    "--bundle",
    "--format=esm",
    "--platform=browser",
    `--outfile=${outFile}`,
  ];
  if (process.platform === "win32") {
    execFileSync("cmd.exe", ["/c", ESBUILD_BIN, ...esbuildArgs], { stdio: "pipe" });
  } else {
    execFileSync(ESBUILD_BIN, esbuildArgs, { stdio: "pipe" });
  }
  workerMod = await import(pathToFileURL(outFile).href);
});

after(() => {
  if (origTimingSafeEqual === undefined) {
    delete crypto.subtle.timingSafeEqual;
  } else {
    Object.defineProperty(crypto.subtle, "timingSafeEqual", {
      configurable: true,
      value: origTimingSafeEqual,
    });
  }
  if (origWebSocketPair === undefined) delete globalThis.WebSocketPair;
  else globalThis.WebSocketPair = origWebSocketPair;
  if (origWsReqRespPair === undefined) delete globalThis.WebSocketRequestResponsePair;
  else globalThis.WebSocketRequestResponsePair = origWsReqRespPair;
  if (tempDir) fs.rmSync(tempDir, { recursive: true, force: true });
});

// Note: Node's standard Response rejects status 101, so for WS upgrade tests we
// temporarily wrap globalThis.Response only inside tests expecting 101.
async function withWsResponse(fn) {
  const RealResponse = globalThis.Response;
  globalThis.Response = class ShimResponse extends RealResponse {
    constructor(body, init = {}) {
      if (init && init.status === 101) {
        return new MockResponse(body, init);
      }
      return new RealResponse(body, init);
    }
  };
  try {
    return await fn();
  } finally {
    globalThis.Response = RealResponse;
  }
}

describe("SEC-01: fail-closed auth, probe, room isolation, newest OPEN socket", () => {
  it("returns 503 when RELAY_TOKEN is missing or < 32 chars on /relay/agent and /relay/probe", async () => {
    for (const token of [undefined, "", SHORT_TOKEN, "x".repeat(31)]) {
      const { fetchWorker } = createHarness(token);
      const agentResp = await fetchWorker(
        new Request("https://relay.test/relay/agent", { headers: wsHeaders() }),
      );
      assert.equal(agentResp.status, 503);
      assert.equal(agentResp.headers.get("x-content-type-options"), "nosniff");
      assert.equal(agentResp.headers.get("cache-control"), "no-store");

      const probeResp = await fetchWorker(
        new Request("https://relay.test/relay/probe", {
          headers: { "X-Relay-Token": token || "" },
        }),
      );
      assert.equal(probeResp.status, 503);
      assert.equal(probeResp.headers.get("x-content-type-options"), "nosniff");
      assert.equal(probeResp.headers.get("cache-control"), "no-store");
    }
  });

  it("returns 401 on missing or wrong X-Relay-Token for both /relay/agent and /relay/probe", async () => {
    const { fetchWorker } = createHarness(VALID_TOKEN);
    for (const badToken of [null, "", WRONG_TOKEN, VALID_TOKEN + "z"]) {
      const headers = wsHeaders(badToken === null ? {} : { "X-Relay-Token": badToken });
      const agentResp = await fetchWorker(new Request("https://relay.test/relay/agent", { headers }));
      assert.equal(agentResp.status, 401);

      const probeHeaders = badToken === null ? {} : { "X-Relay-Token": badToken };
      const probeResp = await fetchWorker(
        new Request("https://relay.test/relay/probe", { headers: probeHeaders }),
      );
      assert.equal(probeResp.status, 401);
    }
  });

  it("enforces RELAY_TOKEN inside RelayRoom.fetch directly (defense-in-depth)", async () => {
    const state = new MockDurableObjectState();
    const roomMissing = new workerMod.RelayRoom(state, { RELAY_ROOM: {} });
    assert.equal(
      (await roomMissing.fetch(new Request("https://relay.test/relay/probe"))).status,
      503,
    );
    assert.equal(
      (
        await roomMissing.fetch(
          new Request("https://relay.test/relay/agent", { headers: wsHeaders() }),
        )
      ).status,
      503,
    );

    const roomValid = new workerMod.RelayRoom(state, {
      RELAY_ROOM: {},
      RELAY_TOKEN: VALID_TOKEN,
    });
    assert.equal(
      (
        await roomValid.fetch(
          new Request("https://relay.test/relay/probe", {
            headers: { "X-Relay-Token": WRONG_TOKEN },
          }),
        )
      ).status,
      401,
    );
    assert.equal(
      (
        await roomValid.fetch(
          new Request("https://relay.test/relay/agent", {
            headers: wsHeaders({ "X-Relay-Token": WRONG_TOKEN }),
          }),
        )
      ).status,
      401,
    );
  });

  it("GET /relay/probe succeeds without evicting an active agent socket", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);
    await withWsResponse(async () => {
      const reg = await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN, "X-Relay-Room": "room_alpha_1" }),
        }),
      );
      assert.equal(reg.status, 101);
    });

    const { state } = getRoom("room_alpha_1");
    const activeAgent = state.getWebSockets("agent")[0];
    assert.equal(activeAgent.readyState, 1);

    const probe = await fetchWorker(
      new Request("https://relay.test/relay/probe", {
        headers: { "X-Relay-Token": VALID_TOKEN, "X-Relay-Room": "room_alpha_1" },
      }),
    );
    assert.equal(probe.status, 200);
    assert.deepEqual(await probe.json(), { ok: true, protocol: "leash-relay-v2" });
    assert.equal(probe.headers.get("x-content-type-options"), "nosniff");
    assert.equal(probe.headers.get("cache-control"), "no-store");
    assert.equal(activeAgent.readyState, 1);
    assert.equal(activeAgent.closed, null);

    // POST /relay/probe is rejected with 405.
    const badMethod = await fetchWorker(
      new Request("https://relay.test/relay/probe", {
        method: "POST",
        headers: { "X-Relay-Token": VALID_TOKEN },
      }),
    );
    assert.equal(badMethod.status, 405);
  });

  it("isolates distinct X-Relay-Room Durable Objects and rejects invalid rooms with 400", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);

    await withWsResponse(async () => {
      const r1 = await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN, "X-Relay-Room": "device_room_01" }),
        }),
      );
      assert.equal(r1.status, 101);
    });

    // Room 01 is online, room 02 is offline, default room is offline, and room 01 agent is untouched.
    const h1 = await fetchWorker(
      new Request("https://relay.test/health", { headers: { "X-Relay-Room": "device_room_01" } }),
    );
    assert.equal(h1.status, 200);
    assert.deepEqual(await h1.json(), { status: "ok", agent_online: true });

    const h2 = await fetchWorker(
      new Request("https://relay.test/health", { headers: { "X-Relay-Room": "device_room_02" } }),
    );
    assert.equal(h2.status, 503);
    assert.deepEqual(await h2.json(), { status: "offline", agent_online: false });

    const hDefault = await fetchWorker(new Request("https://relay.test/health"));
    assert.equal(hDefault.status, 503);
    assert.equal(getRoom("device_room_01").state.getWebSockets("agent")[0].readyState, 1);

    // Invalid rooms return 400.
    for (const invalidRoom of ["", "short", "bad/room", "bad..room", "a".repeat(65), "bad room!"]) {
      const resp = await fetchWorker(
        new Request("https://relay.test/health", { headers: { "X-Relay-Room": invalidRoom } }),
      );
      assert.equal(resp.status, 400, `Expected 400 for room=${JSON.stringify(invalidRoom)}`);
    }
  });

  it("selects newest OPEN agent socket and closes stale/older sockets", async () => {
    const state = new MockDurableObjectState();
    const room = new workerMod.RelayRoom(state, { RELAY_ROOM: {}, RELAY_TOKEN: VALID_TOKEN });

    const olderOpen = new MockWebSocket(1);
    const newestOpen = new MockWebSocket(1);
    const closingSocket = new MockWebSocket(2);
    state.acceptWebSocket(olderOpen, ["agent"]);
    state.acceptWebSocket(newestOpen, ["agent"]);
    state.acceptWebSocket(closingSocket, ["agent"]);

    const health = await room.fetch(new Request("https://relay.test/health"));
    assert.equal(health.status, 200);
    assert.equal(newestOpen.readyState, 1);
    assert.equal(olderOpen.readyState, 3);
    assert.equal(closingSocket.readyState, 3);
  });
});

describe("SEC-17: route/method allowlist, traversal checks, header & response filtering", () => {
  it("blocks disallowed routes, traversal, trailing slashes, queries, and wrong methods", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);
    await withWsResponse(async () => {
      await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN }),
        }),
      );
    });
    const { state } = getRoom("default");
    const agentWs = state.getWebSockets("agent")[0];

    const blocked404 = [
      "https://relay.test/relay/agent/",
      "https://relay.test/relay/unknown",
      "https://relay.test/relay",
      "https://relay.test/../../etc",
      "https://relay.test/photos/..%2fsecret",
      "https://relay.test/photos/foo%5cbar",
      "https://relay.test/photos/a/b",
      "https://relay.test/photos/",
      "https://relay.test/photos/" + "a".repeat(65),
      "https://relay.test/photos/bad.ext",
      "https://relay.test/internal/state",
      "https://relay.test//status",
      "https://relay.test/",
    ];

    for (const url of blocked404) {
      const resp = await fetchWorker(new Request(url, { method: "GET" }));
      assert.equal(resp.status, 404, `Expected 404 for ${url}`);
    }

    // Raw dot-segment URL passed without pre-normalization by Request().
    const rawDotResp = await fetchWorker({
      url: "https://relay.test/../../etc",
      method: "GET",
      headers: new Headers(),
    });
    assert.equal(rawDotResp.status, 404);

    // Wrong methods return 405.
    const wrongMethods = [
      ["DELETE", "https://relay.test/status"],
      ["GET", "https://relay.test/pair"],
      ["GET", "https://relay.test/power"],
      ["PUT", "https://relay.test/power"],
      ["GET", "https://relay.test/camera"],
      ["POST", "https://relay.test/photos"],
      ["POST", "https://relay.test/photos/valid_id-1"],
      ["POST", "https://relay.test/health"],
    ];
    for (const [method, url] of wrongMethods) {
      const resp = await fetchWorker(new Request(url, { method }));
      assert.equal(resp.status, 405, `Expected 405 for ${method} ${url}`);
    }

    // Unexpected query strings rejected.
    const queryResp = await fetchWorker(new Request("https://relay.test/status?debug=1"));
    assert.equal(queryResp.status, 400);

    // Non-WS GET /live rejected with 426.
    const liveHttp = await fetchWorker(new Request("https://relay.test/live"));
    assert.equal(liveHttp.status, 426);

    assert.equal(agentWs.sent.length, 0, "Blocked requests must never reach the agent");
  });

  it("strips spoofed headers, preserves E2EE & signature headers, allows DELETE /power, and filters response headers", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);
    const roomId = "spoofed_room_1";
    await withWsResponse(async () => {
      await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN, "X-Relay-Room": roomId }),
        }),
      );
    });
    const { room, state } = getRoom(roomId);
    const agentWs = state.getWebSockets("agent")[0];

    const reqPromise = fetchWorker(
      new Request("https://relay.test/power", {
        method: "DELETE",
        headers: {
          "content-type": "application/json",
          "x-device-id": "dev-1",
          "x-timestamp": "1234567890",
          "x-nonce": "nonce-1",
          "x-signature": "sig-abc",
          "x-leash-e2ee": "v1",
          "x-leash-e2ee-eph": "eph-xyz",
          "x-relay-auth-only": "1",
          "x-relay-token": VALID_TOKEN,
          "x-relay-room": "spoofed_room_1",
          "x-via-relay": "spoofed",
          host: "evil.example",
          "cf-connecting-ip": "1.2.3.4",
          "cf-ray": "ray-123",
          authorization: "Bearer secret",
          cookie: "sid=abc",
        },
      }),
    );

    await new Promise((r) => setImmediate(r));
    await respondToLastTunnelRequest(room, state, agentWs, (msg) => {
      assert.equal(msg.method, "DELETE");
      assert.equal(msg.path, "/power");
      assert.equal(msg.headers["x-leash-e2ee"], "v1");
      assert.equal(msg.headers["x-leash-e2ee-eph"], "eph-xyz");
      assert.equal(msg.headers["x-signature"], "sig-abc");
      assert.equal(msg.headers["x-device-id"], "dev-1");
      assert.equal(msg.headers["x-timestamp"], "1234567890");
      assert.equal(msg.headers["x-nonce"], "nonce-1");
      assert.equal(msg.headers["x-via-relay"], "1");
      assert.equal(msg.headers["x-relay-auth-only"], undefined);
      assert.equal(msg.headers["x-relay-token"], undefined);
      assert.equal(msg.headers["x-relay-room"], undefined);
      assert.equal(msg.headers["host"], undefined);
      assert.equal(msg.headers["cf-connecting-ip"], undefined);
      assert.equal(msg.headers["cf-ray"], undefined);
      assert.equal(msg.headers["authorization"], undefined);
      assert.equal(msg.headers["cookie"], undefined);
      return {
        status: 200,
        headers: {
          "content-type": "application/json",
          "x-leash-e2ee": "v1",
          "set-cookie": "evil=1",
          "access-control-allow-origin": "*",
          "cache-control": "public, max-age=9999",
          "x-content-type-options": "bad",
        },
        body_b64: workerMod.toBase64(new TextEncoder().encode('{"ok":true}')),
      };
    });

    const resp = await reqPromise;
    assert.equal(resp.status, 200);
    assert.equal(resp.headers.get("x-leash-e2ee"), "v1");
    assert.equal(resp.headers.get("set-cookie"), null);
    assert.equal(resp.headers.get("access-control-allow-origin"), null);
    assert.equal(resp.headers.get("x-content-type-options"), "nosniff");
    assert.equal(resp.headers.get("cache-control"), "no-store");
    assert.deepEqual(await resp.json(), { ok: true });
  });
});

describe("SEC-06, SEC-39, SEC-40: limits, cleanup, WS hygiene, /health, error safety", () => {
  it("enforces streaming request body cap (413) with and without Content-Length", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);
    await withWsResponse(async () => {
      await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN }),
        }),
      );
    });
    const { state } = getRoom("default");
    const agentWs = state.getWebSockets("agent")[0];

    // Content-Length fast path.
    const clResp = await fetchWorker(
      new Request("https://relay.test/pair", {
        method: "POST",
        headers: { "Content-Length": String(256 * 1024 + 1), "Content-Type": "application/json" },
        body: "{}",
      }),
    );
    assert.equal(clResp.status, 413);

    // Streaming body exceeding 256 KiB without Content-Length.
    const stream = new ReadableStream({
      start(controller) {
        controller.enqueue(new Uint8Array(160 * 1024));
        controller.enqueue(new Uint8Array(160 * 1024));
        controller.close();
      },
    });
    const streamResp = await fetchWorker(
      new Request("https://relay.test/pair", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: stream,
        duplex: "half",
      }),
    );
    assert.equal(streamResp.status, 413);
    assert.equal(agentWs.sent.length, 0);
  });

  it("caps pending requests at 32 (503) and cleans up immediately when agent.send throws", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);
    await withWsResponse(async () => {
      await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN }),
        }),
      );
    });
    const { room, state } = getRoom("default");
    const agentWs = state.getWebSockets("agent")[0];

    // Send 32 concurrent requests that remain pending.
    const inFlight = [];
    for (let i = 0; i < 32; i++) {
      inFlight.push(fetchWorker(new Request("https://relay.test/status")));
    }
    await new Promise((r) => setImmediate(r));

    // 33rd request returns 503.
    const overflow = await fetchWorker(new Request("https://relay.test/status"));
    assert.equal(overflow.status, 503);

    // Closing the last agent socket drains all 32 pending requests cleanly (502, no hung timers).
    state.removeSocket(agentWs);
    await room.webSocketClose(agentWs, 1006, "dropped");
    const results = await Promise.all(inFlight);
    for (const r of results) {
      assert.equal(r.status, 502);
    }

    // Re-add agent that throws synchronously on send(); pending must stay empty.
    const throwingAgent = new MockWebSocket(1);
    throwingAgent.throwOnSend = true;
    state.acceptWebSocket(throwingAgent, ["agent"]);
    const throwResp = await fetchWorker(new Request("https://relay.test/status"));
    assert.equal(throwResp.status, 502);
    const bodyText = await throwResp.text();
    assert.ok(!bodyText.includes("Simulated send failure"), "Must not leak raw error message");

    // Verify slot wasn't leaked by replacing with a healthy agent and succeeding.
    state.removeSocket(throwingAgent);
    const healthyAgent = new MockWebSocket(1);
    state.acceptWebSocket(healthyAgent, ["agent"]);
    const okPromise = fetchWorker(new Request("https://relay.test/status"));
    await new Promise((r) => setImmediate(r));
    await respondToLastTunnelRequest(room, state, healthyAgent, () => ({
      status: 204,
      headers: {},
      body_b64: "",
    }));
    assert.equal((await okPromise).status, 204);
  });

  it("returns 502 on invalid tunnelResp.status and bad base64 without crashing", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);
    await withWsResponse(async () => {
      await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN }),
        }),
      );
    });
    const { room, state } = getRoom("default");
    const agentWs = state.getWebSockets("agent")[0];

    for (const badResp of [
      { status: 101, headers: {}, body_b64: "" },
      { status: 999, headers: {}, body_b64: "" },
      { status: "200", headers: {}, body_b64: "" },
      { status: 200, headers: {}, body_b64: "!!!not-valid-base64!!!" },
      { status: 200, headers: {}, body_b64: "A".repeat(Math.ceil((4 * 1024 * 1024) / 3) * 4 + 4) },
    ]) {
      const p = fetchWorker(new Request("https://relay.test/photos/abc123"));
      await new Promise((r) => setImmediate(r));
      await respondToLastTunnelRequest(room, state, agentWs, () => badResp);
      const r = await p;
      assert.equal(r.status, 502);
      assert.equal(r.headers.get("x-content-type-options"), "nosniff");
      assert.equal(r.headers.get("cache-control"), "no-store");
    }
  });

  it("blocks Origin on /relay/agent, checks Connection: Upgrade, caps clients/telemetry, expires clients, and closes on agent disconnect", async () => {
    const { fetchWorker, getRoom } = createHarness(VALID_TOKEN);

    // Reject browser Origin header (CSWSH).
    const originResp = await fetchWorker(
      new Request("https://relay.test/relay/agent", {
        headers: wsHeaders({ "X-Relay-Token": VALID_TOKEN, Origin: "https://evil.example" }),
      }),
    );
    assert.equal(originResp.status, 403);

    // Reject Upgrade without Connection: upgrade.
    const badConnResp = await fetchWorker(
      new Request("https://relay.test/relay/agent", {
        headers: { "X-Relay-Token": VALID_TOKEN, Upgrade: "websocket", Connection: "keep-alive" },
      }),
    );
    assert.equal(badConnResp.status, 426);

    // Register agent cleanly (case-insensitive header values).
    await withWsResponse(async () => {
      const reg = await fetchWorker(
        new Request("https://relay.test/relay/agent", {
          headers: {
            "X-Relay-Token": VALID_TOKEN,
            upgrade: "WEBSOCKET",
            connection: "keep-alive, upgrade",
          },
        }),
      );
      assert.equal(reg.status, 101);
    });
    const { room, state } = getRoom("default");
    const agentWs = state.getWebSockets("agent")[0];

    // Connect 4 live clients (5th returns 429).
    const acceptedClients = [];
    for (let i = 0; i < 4; i++) {
      await withWsResponse(async () => {
        const livePromise = fetchWorker(
          new Request("https://relay.test/live", {
            headers: wsHeaders({ "x-signature": "sig", "x-relay-auth-only": "spoof" }),
          }),
        );
        await new Promise((r) => setImmediate(r));
        await respondToLastTunnelRequest(room, state, agentWs, (msg) => {
          assert.equal(msg.headers["x-relay-auth-only"], "1");
          assert.equal(msg.headers["x-via-relay"], "1");
          return { status: 200, headers: {}, body_b64: "" };
        });
        const resp = await livePromise;
        assert.equal(resp.status, 101);
        acceptedClients.push(resp.webSocket.peer);
      });
    }

    const fifth = await fetchWorker(new Request("https://relay.test/live", { headers: wsHeaders() }));
    assert.equal(fifth.status, 429);

    // Telemetry: valid JSON forwarded; invalid JSON and >64 KiB dropped.
    await room.webSocketMessage(
      agentWs,
      JSON.stringify({ type: "telemetry", payload: "not json" }),
    );
    await room.webSocketMessage(
      agentWs,
      JSON.stringify({ type: "telemetry", payload: JSON.stringify({ pad: "x".repeat(65 * 1024) }) }),
    );
    assert.equal(acceptedClients[0].sent.length, 0);

    const validTelemetry = JSON.stringify({ cpu: 42 });
    await room.webSocketMessage(
      agentWs,
      JSON.stringify({ type: "telemetry", payload: validTelemetry }),
    );
    assert.deepEqual(acceptedClients[0].sent, [validTelemetry]);

    // Client WS accepts "ping" and closes invalid frame.
    await room.webSocketMessage(acceptedClients[0], "ping");
    assert.equal(acceptedClients[0].sent[1], "pong");
    await room.webSocketMessage(acceptedClients[1], "unexpected command");
    assert.equal(acceptedClients[1].closed?.code, 1008);

    // Expired client closes with 4001 on alarm.
    acceptedClients[2].serializeAttachment({ connectedAt: Date.now() - 16 * 60 * 1000 });
    await room.alarm();
    assert.equal(acceptedClients[2].closed?.code, 4001);

    // Verify remaining open client closes with 1012 when agent disconnects,
    // and always clean up in-memory expiry timers even if an assertion fails.
    try {
      state.removeSocket(agentWs);
      await room.webSocketClose(agentWs, 1001, "bye");
      assert.equal(acceptedClients[3].closed?.code, 1012);
    } finally {
      for (const c of acceptedClients) {
        await room.webSocketClose(c, 1000, "cleanup");
      }
    }
  });

  it("/health omits live_clients and sets nosniff + no-store", async () => {
    const { fetchWorker } = createHarness(VALID_TOKEN);
    const resp = await fetchWorker(new Request("https://relay.test/health"));
    assert.equal(resp.status, 503);
    const json = await resp.json();
    assert.deepEqual(json, { status: "offline", agent_online: false });
    assert.equal("live_clients" in json, false);
    assert.equal(resp.headers.get("x-content-type-options"), "nosniff");
    assert.equal(resp.headers.get("cache-control"), "no-store");
  });

  it("toBase64 / fromBase64 handle multi-chunk payloads and reject invalid inputs", () => {
    const big = new Uint8Array(70_000);
    for (let i = 0; i < big.length; i++) big[i] = i % 256;
    const encoded = workerMod.toBase64(big);
    const decoded = workerMod.fromBase64(encoded, 100_000);
    assert.deepEqual(decoded, big);
    assert.equal(workerMod.fromBase64(encoded, 10_000), null);
    assert.equal(workerMod.fromBase64("YW\nJj", 100), null);
    assert.equal(workerMod.fromBase64("bad!", 100), null);
  });
});
