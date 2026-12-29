export interface Env {
  RELAY_ROOM: DurableObjectNamespace;
  RELAY_TOKEN?: string;
}

interface TunnelRequest {
  type: "http_request";
  id: string;
  method: string;
  path: string;
  headers: Record<string, string>;
  body_b64: string;
}

interface TunnelResponse {
  type: "http_response";
  id: string;
  status: number;
  headers: Record<string, string>;
  body_b64: string;
}

interface PendingEntry {
  resolve: (resp: TunnelResponse) => void;
  reject: (err: RelayError) => void;
  timer: ReturnType<typeof setTimeout>;
}

interface ClientAttachment {
  connectedAt: number;
}

class RelayError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
    public readonly publicMessage: string,
  ) {
    super(publicMessage);
    this.name = "RelayError";
  }
}

export const MIN_RELAY_TOKEN_LEN = 32;
export const DEFAULT_ROOM_ID = "default";
export const MAX_REQUEST_BODY_BYTES = 256 * 1024; // 256 KiB
export const MAX_RESPONSE_BODY_BYTES = 4 * 1024 * 1024; // 4 MiB
export const MAX_PENDING_REQUESTS = 32;
export const MAX_CLIENT_WEBSOCKETS = 4;
export const AUTH_CHECK_TIMEOUT_MS = 8_000;
export const REQUEST_TIMEOUT_MS = 15_000;
export const CLIENT_WS_MAX_LIFETIME_MS = 15 * 60 * 1000; // 15 minutes
export const MAX_TELEMETRY_BYTES = 64 * 1024; // 64 KiB
export const MAX_AGENT_WS_MESSAGE_BYTES = 6 * 1024 * 1024; // 6 MiB envelope cap
export const MAX_CLIENT_WS_MESSAGE_BYTES = 64;

const WS_READY_STATE_OPEN = 1;
const ROOM_ID_RE = /^[A-Za-z0-9_-]{8,64}$/;
const PHOTO_ID_RE = /^[A-Za-z0-9_-]{1,64}$/;
const BASE64_RE = /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/;
const CONTENT_LENGTH_RE = /^\d+$/;
const CONTROL_CHAR_RE = /[\x00-\x1f\x7f]/;

const SECURITY_HEADERS: Record<string, string> = {
  "X-Content-Type-Options": "nosniff",
  "Cache-Control": "no-store",
};

const ALLOWED_HTTP_REQUEST_HEADERS = new Set([
  "content-type",
  "x-device-id",
  "x-timestamp",
  "x-nonce",
  "x-signature",
  "x-leash-e2ee",
  "x-leash-e2ee-eph",
  "accept",
]);

const ALLOWED_WS_AUTH_HEADERS = new Set([
  "content-type",
  "x-device-id",
  "x-timestamp",
  "x-nonce",
  "x-signature",
  "x-leash-e2ee",
  "x-leash-e2ee-eph",
  "accept",
  "upgrade",
  "connection",
  "sec-websocket-key",
  "sec-websocket-version",
  "sec-websocket-extensions",
]);

const ALLOWED_RESPONSE_HEADERS = new Set([
  "content-type",
  "x-leash-e2ee",
  "content-disposition",
  "cache-control",
  "x-content-type-options",
]);

const EXACT_ROUTE_METHODS = new Map<string, readonly string[]>([
  ["/pair", ["POST"]],
  ["/status", ["GET"]],
  ["/activity", ["GET"]],
  ["/live", ["GET"]],
  ["/power", ["POST", "DELETE"]],
  ["/camera", ["POST"]],
  ["/photos", ["GET"]],
]);

const encoder = new TextEncoder();

function jsonResponse(
  status: number,
  body: Record<string, unknown>,
  extraHeaders?: Record<string, string>,
): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "Content-Type": "application/json",
      ...SECURITY_HEADERS,
      ...(extraHeaders ?? {}),
    },
  });
}

function jsonError(
  status: number,
  code: string,
  message: string,
  extraHeaders?: Record<string, string>,
): Response {
  return jsonResponse(status, { code, message }, extraHeaders);
}

/**
 * Extracts the raw request path before `new URL()` dot-segment normalization.
 */
export function extractRawPath(urlString: string): string | null {
  const schemeEnd = urlString.indexOf("://");
  if (schemeEnd === -1) return null;
  const pathStart = urlString.indexOf("/", schemeEnd + 3);
  if (pathStart === -1) return "/";
  const queryIdx = urlString.indexOf("?", pathStart);
  const hashIdx = urlString.indexOf("#", pathStart);
  let pathEnd = urlString.length;
  if (queryIdx !== -1 && queryIdx < pathEnd) pathEnd = queryIdx;
  if (hashIdx !== -1 && hashIdx < pathEnd) pathEnd = hashIdx;
  return urlString.slice(pathStart, pathEnd);
}

function hasUnsafePathSequence(path: string): boolean {
  if (!path.startsWith("/")) return true;
  if (CONTROL_CHAR_RE.test(path)) return true;
  if (path.includes("..") || path.includes("\\") || path.includes("//")) return true;
  const lower = path.toLowerCase();
  if (
    lower.includes("%2f") ||
    lower.includes("%5c") ||
    lower.includes("%2e") ||
    lower.includes("%00") ||
    lower.includes("%")
  ) {
    return true;
  }
  return false;
}

export function validateRequestTarget(
  requestUrl: string,
): { ok: true; path: string } | { ok: false; response: Response } {
  const rawPath = extractRawPath(requestUrl);
  let parsed: URL;
  try {
    parsed = new URL(requestUrl);
  } catch {
    return { ok: false, response: jsonError(400, "INVALID_URL", "Invalid request URL") };
  }
  if (!rawPath || hasUnsafePathSequence(rawPath) || hasUnsafePathSequence(parsed.pathname)) {
    return { ok: false, response: jsonError(404, "NOT_FOUND", "Route not found") };
  }
  if (rawPath !== parsed.pathname) {
    return { ok: false, response: jsonError(404, "NOT_FOUND", "Route not found") };
  }
  if (parsed.search.length > 0 || parsed.hash.length > 0) {
    return { ok: false, response: jsonError(400, "INVALID_QUERY", "Query strings are not allowed") };
  }
  return { ok: true, path: parsed.pathname };
}

export function matchProxiedRoute(
  method: string,
  path: string,
): { allowed: true } | { allowed: false; status: 404 | 405; allow?: string } {
  const exactMethods = EXACT_ROUTE_METHODS.get(path);
  if (exactMethods) {
    if (exactMethods.includes(method)) return { allowed: true };
    return { allowed: false, status: 405, allow: exactMethods.join(", ") };
  }

  if (path.startsWith("/photos/")) {
    const id = path.slice("/photos/".length);
    if (!PHOTO_ID_RE.test(id)) {
      return { allowed: false, status: 404 };
    }
    if (method === "GET" || method === "DELETE") {
      return { allowed: true };
    }
    return { allowed: false, status: 405, allow: "GET, DELETE" };
  }

  return { allowed: false, status: 404 };
}

export function resolveRoomId(
  request: Request,
): { ok: true; roomId: string } | { ok: false; response: Response } {
  const raw = request.headers.get("X-Relay-Room");
  if (raw === null) {
    return { ok: true, roomId: DEFAULT_ROOM_ID };
  }
  if (!ROOM_ID_RE.test(raw)) {
    return { ok: false, response: jsonError(400, "INVALID_ROOM", "Invalid X-Relay-Room header") };
  }
  return { ok: true, roomId: raw };
}

export async function verifyRelayToken(request: Request, env: Env): Promise<Response | null> {
  const configured = env?.RELAY_TOKEN;
  if (typeof configured !== "string" || configured.length < MIN_RELAY_TOKEN_LEN) {
    return jsonError(
      503,
      "RELAY_MISCONFIGURED",
      "Relay authentication token is not properly configured",
    );
  }
  const supplied = request.headers.get("X-Relay-Token");
  if (!supplied) {
    return jsonError(401, "RELAY_UNAUTHORIZED", "Invalid X-Relay-Token");
  }
  const [expectedDigest, suppliedDigest] = await Promise.all([
    crypto.subtle.digest("SHA-256", encoder.encode(configured)),
    crypto.subtle.digest("SHA-256", encoder.encode(supplied)),
  ]);
  if (!crypto.subtle.timingSafeEqual(expectedDigest, suppliedDigest)) {
    return jsonError(401, "RELAY_UNAUTHORIZED", "Invalid X-Relay-Token");
  }
  return null;
}

export function isWebSocketUpgrade(request: Request): boolean {
  if (request.method !== "GET") return false;
  const upgrade = (request.headers.get("Upgrade") || "").trim().toLowerCase();
  if (upgrade !== "websocket") return false;
  const connection = request.headers.get("Connection") || "";
  return connection
    .toLowerCase()
    .split(",")
    .some((token) => token.trim() === "upgrade");
}

function isSafeHeaderValue(value: string): boolean {
  return !value.includes("\r") && !value.includes("\n") && !value.includes("\0");
}

function collectHopByHopHeaders(headers: Headers): Set<string> {
  const hop = new Set<string>();
  const connection = headers.get("Connection");
  if (!connection) return hop;
  for (const part of connection.split(",")) {
    const token = part.trim().toLowerCase();
    if (token) hop.add(token);
  }
  return hop;
}

export function filterRequestHeaders(
  source: Headers,
  options: { isWsAuthCheck: boolean },
): Record<string, string> {
  const allowlist = options.isWsAuthCheck ? ALLOWED_WS_AUTH_HEADERS : ALLOWED_HTTP_REQUEST_HEADERS;
  const dynamicHop = options.isWsAuthCheck ? new Set<string>() : collectHopByHopHeaders(source);
  const out: Record<string, string> = {};
  source.forEach((value, key) => {
    const lower = key.toLowerCase();
    if (!allowlist.has(lower)) return;
    if (dynamicHop.has(lower)) return;
    if (!isSafeHeaderValue(value)) return;
    out[lower] = value;
  });
  out["x-via-relay"] = "1";
  if (options.isWsAuthCheck) {
    out["x-relay-auth-only"] = "1";
  }
  return out;
}

export function filterResponseHeaders(rawHeaders: unknown): Headers {
  const out = new Headers();
  if (rawHeaders && typeof rawHeaders === "object" && !Array.isArray(rawHeaders)) {
    for (const [key, value] of Object.entries(rawHeaders as Record<string, unknown>)) {
      if (typeof value !== "string") continue;
      const lower = key.toLowerCase();
      if (!ALLOWED_RESPONSE_HEADERS.has(lower)) continue;
      if (!isSafeHeaderValue(value)) continue;
      out.set(lower, value);
    }
  }
  out.set("X-Content-Type-Options", "nosniff");
  out.set("Cache-Control", "no-store");
  return out;
}

async function readBodyWithLimit(
  request: Request,
  maxBytes: number,
): Promise<{ ok: true; bytes: Uint8Array } | { ok: false; response: Response }> {
  const contentLength = request.headers.get("Content-Length");
  if (contentLength !== null) {
    const trimmed = contentLength.trim();
    if (!CONTENT_LENGTH_RE.test(trimmed)) {
      return { ok: false, response: jsonError(400, "INVALID_CONTENT_LENGTH", "Invalid Content-Length header") };
    }
    const declared = Number(trimmed);
    if (!Number.isSafeInteger(declared) || declared > maxBytes) {
      return { ok: false, response: jsonError(413, "PAYLOAD_TOO_LARGE", "Request body exceeds maximum allowed size") };
    }
  }

  if (!request.body) {
    return { ok: true, bytes: new Uint8Array(0) };
  }

  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let totalBytes = 0;

  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!value || value.byteLength === 0) continue;
      totalBytes += value.byteLength;
      if (totalBytes > maxBytes) {
        await reader.cancel("Payload too large").catch(() => {});
        return {
          ok: false,
          response: jsonError(413, "PAYLOAD_TOO_LARGE", "Request body exceeds maximum allowed size"),
        };
      }
      chunks.push(value);
    }
  } catch {
    return { ok: false, response: jsonError(400, "INVALID_BODY", "Failed to read request body") };
  } finally {
    try {
      reader.releaseLock();
    } catch {}
  }

  const merged = new Uint8Array(totalBytes);
  let offset = 0;
  for (const chunk of chunks) {
    merged.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return { ok: true, bytes: merged };
}

function buildResponseFromTunnel(tunnelResp: TunnelResponse, maxBodyBytes: number): Response {
  if (
    !tunnelResp ||
    typeof tunnelResp !== "object" ||
    typeof tunnelResp.status !== "number" ||
    !Number.isInteger(tunnelResp.status) ||
    tunnelResp.status < 200 ||
    tunnelResp.status > 599
  ) {
    return jsonError(502, "RELAY_BAD_GATEWAY", "Invalid response status from laptop agent");
  }

  const rawBody = tunnelResp.body_b64 === undefined ? "" : tunnelResp.body_b64;
  if (typeof rawBody !== "string") {
    return jsonError(502, "RELAY_BAD_GATEWAY", "Invalid response payload from laptop agent");
  }
  const respBytes = fromBase64(rawBody, maxBodyBytes);
  if (respBytes === null) {
    return jsonError(502, "RELAY_BAD_GATEWAY", "Invalid response payload from laptop agent");
  }

  const respHeaders = filterResponseHeaders(tunnelResp.headers);
  const isNullBodyStatus =
    tunnelResp.status === 204 || tunnelResp.status === 205 || tunnelResp.status === 304;
  return new Response(isNullBodyStatus ? null : respBytes, {
    status: tunnelResp.status,
    headers: respHeaders,
  });
}

function isValidJsonObjectString(raw: string): boolean {
  try {
    const parsed: unknown = JSON.parse(raw);
    return parsed !== null && typeof parsed === "object";
  } catch {
    return false;
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const target = validateRequestTarget(request.url);
    if (!target.ok) return target.response;
    const { path } = target;

    // Authenticated control plane endpoints (require valid RELAY_TOKEN and fail closed).
    if (path === "/relay/agent" || path === "/relay/probe") {
      const authError = await verifyRelayToken(request, env);
      if (authError) return authError;

      const room = resolveRoomId(request);
      if (!room.ok) return room.response;

      if (path === "/relay/probe") {
        if (request.method !== "GET") {
          return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", { Allow: "GET" });
        }
      } else {
        if (request.headers.has("Origin")) {
          return jsonError(403, "ORIGIN_FORBIDDEN", "Browser origins are not allowed on /relay/agent");
        }
        if (request.method !== "GET") {
          return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", { Allow: "GET" });
        }
        if (!isWebSocketUpgrade(request)) {
          return jsonError(426, "UPGRADE_REQUIRED", "WebSocket upgrade required");
        }
      }

      const id = env.RELAY_ROOM.idFromName(room.roomId);
      const stub = env.RELAY_ROOM.get(id);
      return stub.fetch(request);
    }

    // Reject all other /relay/* paths.
    if (path === "/relay" || path.startsWith("/relay/")) {
      return jsonError(404, "NOT_FOUND", "Route not found");
    }

    // Health check route (minimized response without client counts).
    if (path === "/health") {
      if (request.method !== "GET") {
        return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", { Allow: "GET" });
      }
      const room = resolveRoomId(request);
      if (!room.ok) return room.response;
      const id = env.RELAY_ROOM.idFromName(room.roomId);
      const stub = env.RELAY_ROOM.get(id);
      return stub.fetch(request);
    }

    // Strict normalized route + method allowlist for proxied requests.
    const route = matchProxiedRoute(request.method, path);
    if (!route.allowed) {
      if (route.status === 405) {
        return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", {
          Allow: route.allow || "",
        });
      }
      return jsonError(404, "NOT_FOUND", "Route not found");
    }

    if (path === "/live" && !isWebSocketUpgrade(request)) {
      return jsonError(426, "UPGRADE_REQUIRED", "WebSocket upgrade required");
    }

    const room = resolveRoomId(request);
    if (!room.ok) return room.response;

    const id = env.RELAY_ROOM.idFromName(room.roomId);
    const stub = env.RELAY_ROOM.get(id);
    return stub.fetch(request);
  },
};

export class RelayRoom implements DurableObject {
  private pending = new Map<string, PendingEntry>();
  private clientTimers = new Map<WebSocket, ReturnType<typeof setTimeout>>();

  constructor(
    private readonly state: DurableObjectState,
    private readonly env: Env,
  ) {
    // Allow hibernated WebSockets to answer text "ping" with "pong" at the edge
    // without waking this Durable Object.
    this.state.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  private getAgentSocket(exclude?: WebSocket): WebSocket | null {
    const agents = this.state.getWebSockets("agent");
    let newestOpen: WebSocket | null = null;
    for (let i = agents.length - 1; i >= 0; i--) {
      const ws = agents[i];
      if (ws === exclude) continue;
      if (ws.readyState === WS_READY_STATE_OPEN && newestOpen === null) {
        newestOpen = ws;
      } else {
        try {
          ws.close(
            1000,
            ws.readyState === WS_READY_STATE_OPEN
              ? "Replaced by newer agent session"
              : "Stale agent session",
          );
        } catch {}
      }
    }
    return newestOpen;
  }

  private getOpenClientSockets(): WebSocket[] {
    const clients = this.state.getWebSockets("client");
    const open: WebSocket[] = [];
    for (const c of clients) {
      if (c.readyState === WS_READY_STATE_OPEN) {
        if (this.isClientExpired(c)) {
          this.closeClientSocket(c, 4001, "Session expired — reconnect");
        } else {
          open.push(c);
        }
      } else {
        this.clearClientTimer(c);
        try {
          c.close(1000, "Stale client session");
        } catch {}
      }
    }
    return open;
  }

  private getClientConnectedAt(ws: WebSocket): number | null {
    if (typeof ws.deserializeAttachment !== "function") return null;
    try {
      const att = ws.deserializeAttachment() as Partial<ClientAttachment> | null;
      if (att && typeof att.connectedAt === "number" && Number.isFinite(att.connectedAt)) {
        return att.connectedAt;
      }
    } catch {}
    return null;
  }

  private isClientExpired(ws: WebSocket, now: number = Date.now()): boolean {
    const connectedAt = this.getClientConnectedAt(ws);
    if (connectedAt === null) return false;
    return now - connectedAt >= CLIENT_WS_MAX_LIFETIME_MS;
  }

  private clearClientTimer(ws: WebSocket): void {
    const timer = this.clientTimers.get(ws);
    if (timer !== undefined) {
      clearTimeout(timer);
      this.clientTimers.delete(ws);
    }
  }

  private closeClientSocket(ws: WebSocket, code: number, reason: string): void {
    this.clearClientTimer(ws);
    try {
      ws.close(code, reason);
    } catch {}
  }

  private closeAllClients(code: number, reason: string): void {
    for (const c of this.state.getWebSockets("client")) {
      this.closeClientSocket(c, code, reason);
    }
  }

  private scheduleClientExpiry(ws: WebSocket, connectedAt: number): void {
    if (typeof ws.serializeAttachment === "function") {
      try {
        ws.serializeAttachment({ connectedAt } satisfies ClientAttachment);
      } catch {}
    }

    this.clearClientTimer(ws);
    const timer = setTimeout(() => {
      this.closeClientSocket(ws, 4001, "Session expired — reconnect");
      this.notifyAgentClientCount();
    }, CLIENT_WS_MAX_LIFETIME_MS);
    this.clientTimers.set(ws, timer);

    void this.scheduleNextAlarm();
  }

  private async scheduleNextAlarm(): Promise<void> {
    if (typeof this.state.storage?.setAlarm !== "function") return;
    let earliest: number | null = null;
    for (const c of this.state.getWebSockets("client")) {
      if (c.readyState !== WS_READY_STATE_OPEN) continue;
      const connectedAt = this.getClientConnectedAt(c);
      if (connectedAt === null) continue;
      const expiresAt = connectedAt + CLIENT_WS_MAX_LIFETIME_MS;
      if (earliest === null || expiresAt < earliest) {
        earliest = expiresAt;
      }
    }
    if (earliest !== null) {
      try {
        await this.state.storage.setAlarm(Math.max(earliest, Date.now() + 1_000));
      } catch {}
    }
  }

  private drainPending(reason: string): void {
    for (const [id, entry] of this.pending.entries()) {
      clearTimeout(entry.timer);
      this.pending.delete(id);
      entry.reject(new RelayError(502, "RELAY_AGENT_DISCONNECTED", reason));
    }
  }

  private notifyAgentClientCount(): void {
    const agent = this.getAgentSocket();
    if (!agent) return;
    const count = this.getOpenClientSockets().length;
    try {
      agent.send(JSON.stringify({ type: "clients_changed", count }));
    } catch {
      // Agent socket may have closed concurrently.
    }
  }

  private sendTunnelRequest(
    agent: WebSocket,
    tunnelReq: TunnelRequest,
    timeoutMs: number,
  ): Promise<TunnelResponse> {
    if (this.pending.size >= MAX_PENDING_REQUESTS) {
      return Promise.reject(
        new RelayError(503, "RELAY_BUSY", "Relay is temporarily at capacity"),
      );
    }

    return new Promise<TunnelResponse>((resolve, reject) => {
      const timer = setTimeout(() => {
        if (this.pending.delete(tunnelReq.id)) {
          reject(new RelayError(504, "RELAY_TIMEOUT", "Relay timed out waiting for laptop agent"));
        }
      }, timeoutMs);

      this.pending.set(tunnelReq.id, { resolve, reject, timer });

      try {
        agent.send(JSON.stringify(tunnelReq));
      } catch {
        clearTimeout(timer);
        this.pending.delete(tunnelReq.id);
        reject(new RelayError(502, "RELAY_BAD_GATEWAY", "Failed to reach laptop agent"));
      }
    });
  }

  async alarm(): Promise<void> {
    let closedAny = false;
    const now = Date.now();
    for (const c of this.state.getWebSockets("client")) {
      if (this.isClientExpired(c, now)) {
        this.closeClientSocket(c, 4001, "Session expired — reconnect");
        closedAny = true;
      }
    }
    if (closedAny) {
      this.notifyAgentClientCount();
    }
    await this.scheduleNextAlarm();
  }

  async fetch(request: Request): Promise<Response> {
    const target = validateRequestTarget(request.url);
    if (!target.ok) return target.response;
    const { path } = target;

    // 0. Health check reports true laptop agent presence without client count oracle.
    if (path === "/health") {
      if (request.method !== "GET") {
        return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", { Allow: "GET" });
      }
      const online = this.getAgentSocket() !== null;
      return jsonResponse(online ? 200 : 503, {
        status: online ? "ok" : "offline",
        agent_online: online,
      });
    }

    // 1. Non-evicting authenticated relay probe (defense-in-depth auth check).
    if (path === "/relay/probe") {
      const authError = await verifyRelayToken(request, this.env);
      if (authError) return authError;
      if (request.method !== "GET") {
        return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", { Allow: "GET" });
      }
      return jsonResponse(200, { ok: true, protocol: "leash-relay-v2" });
    }

    // 2. Outbound hibernatable WebSocket from Windows LeashService (defense-in-depth auth check).
    if (path === "/relay/agent") {
      const authError = await verifyRelayToken(request, this.env);
      if (authError) return authError;
      if (request.headers.has("Origin")) {
        return jsonError(403, "ORIGIN_FORBIDDEN", "Browser origins are not allowed on /relay/agent");
      }
      if (request.method !== "GET") {
        return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", { Allow: "GET" });
      }
      if (!isWebSocketUpgrade(request)) {
        return jsonError(426, "UPGRADE_REQUIRED", "WebSocket upgrade required");
      }

      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);

      // Drain in-flight requests bound to replaced agent session before swapping.
      this.drainPending("Laptop agent session replaced");
      for (const old of this.state.getWebSockets("agent")) {
        try {
          old.close(1000, "Replaced by newer agent session");
        } catch {}
      }

      this.state.acceptWebSocket(server, ["agent"]);
      const count = this.getOpenClientSockets().length;
      if (count > 0) {
        try {
          server.send(JSON.stringify({ type: "clients_changed", count }));
        } catch {}
      }

      return new Response(null, { status: 101, webSocket: client });
    }

    if (path === "/relay" || path.startsWith("/relay/")) {
      return jsonError(404, "NOT_FOUND", "Route not found");
    }

    const route = matchProxiedRoute(request.method, path);
    if (!route.allowed) {
      if (route.status === 405) {
        return jsonError(405, "METHOD_NOT_ALLOWED", "Method not allowed", {
          Allow: route.allow || "",
        });
      }
      return jsonError(404, "NOT_FOUND", "Route not found");
    }

    // 3. Live WebSocket from Android phone (/live) - verify device signature via agent.
    if (path === "/live") {
      if (!isWebSocketUpgrade(request)) {
        return jsonError(426, "UPGRADE_REQUIRED", "WebSocket upgrade required");
      }

      const agent = this.getAgentSocket();
      if (!agent) {
        return jsonError(503, "AGENT_OFFLINE", "Laptop agent is not connected to relay");
      }

      if (this.getOpenClientSockets().length >= MAX_CLIENT_WEBSOCKETS) {
        return jsonError(429, "TOO_MANY_CLIENTS", "Maximum concurrent live sessions reached");
      }

      const authHeaders = filterRequestHeaders(request.headers, { isWsAuthCheck: true });
      const authCheck: TunnelRequest = {
        type: "http_request",
        id: crypto.randomUUID(),
        method: "GET",
        path: "/live",
        headers: authHeaders,
        body_b64: "",
      };

      try {
        const authResp = await this.sendTunnelRequest(agent, authCheck, AUTH_CHECK_TIMEOUT_MS);
        if (authResp.status !== 200) {
          return buildResponseFromTunnel(authResp, MAX_REQUEST_BODY_BYTES);
        }
      } catch (err) {
        if (err instanceof RelayError) {
          return jsonError(err.status, err.code, err.publicMessage);
        }
        return jsonError(502, "RELAY_BAD_GATEWAY", "Could not verify WebSocket signature");
      }

      // Re-check cap and agent presence after async auth check to prevent races.
      if (!this.getAgentSocket()) {
        return jsonError(503, "AGENT_OFFLINE", "Laptop agent is not connected to relay");
      }
      if (this.getOpenClientSockets().length >= MAX_CLIENT_WEBSOCKETS) {
        return jsonError(429, "TOO_MANY_CLIENTS", "Maximum concurrent live sessions reached");
      }

      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);
      this.state.acceptWebSocket(server, ["client"]);
      this.scheduleClientExpiry(server, Date.now());
      this.notifyAgentClientCount();
      return new Response(null, { status: 101, webSocket: client });
    }

    // 4. Forward allowlisted HTTP requests from Android phone to Windows LeashService.
    const agent = this.getAgentSocket();
    if (!agent) {
      return jsonError(503, "AGENT_OFFLINE", "Laptop agent is not connected to relay");
    }

    if (this.pending.size >= MAX_PENDING_REQUESTS) {
      return jsonError(503, "RELAY_BUSY", "Relay is temporarily at capacity");
    }

    const bodyResult = await readBodyWithLimit(request, MAX_REQUEST_BODY_BYTES);
    if (!bodyResult.ok) return bodyResult.response;

    const reqId = crypto.randomUUID();
    const headers = filterRequestHeaders(request.headers, { isWsAuthCheck: false });
    const tunnelReq: TunnelRequest = {
      type: "http_request",
      id: reqId,
      method: request.method,
      path,
      headers,
      body_b64: toBase64(bodyResult.bytes),
    };

    try {
      const tunnelResp = await this.sendTunnelRequest(agent, tunnelReq, REQUEST_TIMEOUT_MS);
      return buildResponseFromTunnel(tunnelResp, MAX_RESPONSE_BODY_BYTES);
    } catch (err) {
      if (err instanceof RelayError) {
        return jsonError(err.status, err.code, err.publicMessage);
      }
      return jsonError(502, "RELAY_BAD_GATEWAY", "Failed to process relay request");
    }
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    const tags = this.state.getTags(ws);

    if (tags.includes("client")) {
      if (this.isClientExpired(ws)) {
        this.closeClientSocket(ws, 4001, "Session expired — reconnect");
        this.notifyAgentClientCount();
        return;
      }
      if (typeof message !== "string") {
        this.closeClientSocket(ws, 1003, "Unsupported client frame");
        this.notifyAgentClientCount();
        return;
      }
      if (message.length > MAX_CLIENT_WS_MESSAGE_BYTES) {
        this.closeClientSocket(ws, 1009, "Client frame too large");
        this.notifyAgentClientCount();
        return;
      }
      if (message === "ping") {
        try {
          ws.send("pong");
        } catch {
          this.closeClientSocket(ws, 1011, "Client send failed");
          this.notifyAgentClientCount();
        }
        return;
      }
      // Reject unexpected client frames so unprivileged clients cannot spam the DO.
      this.closeClientSocket(ws, 1008, "Unsupported client message");
      this.notifyAgentClientCount();
      return;
    }

    if (!tags.includes("agent")) return;
    if (typeof message !== "string") return;
    if (message.length > MAX_AGENT_WS_MESSAGE_BYTES) return;
    if (
      message.length * 3 > MAX_AGENT_WS_MESSAGE_BYTES &&
      encoder.encode(message).byteLength > MAX_AGENT_WS_MESSAGE_BYTES
    ) {
      return;
    }

    let msg: Record<string, unknown>;
    try {
      const parsed: unknown = JSON.parse(message);
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return;
      msg = parsed as Record<string, unknown>;
    } catch {
      return;
    }

    if (msg.type === "http_response" && typeof msg.id === "string") {
      const entry = this.pending.get(msg.id);
      if (entry) {
        clearTimeout(entry.timer);
        this.pending.delete(msg.id);
        entry.resolve(msg as unknown as TunnelResponse);
      }
    } else if (msg.type === "telemetry" && typeof msg.payload === "string") {
      if (msg.payload.length > MAX_TELEMETRY_BYTES) return;
      if (
        msg.payload.length * 3 > MAX_TELEMETRY_BYTES &&
        encoder.encode(msg.payload).byteLength > MAX_TELEMETRY_BYTES
      ) {
        return;
      }
      if (!isValidJsonObjectString(msg.payload)) return;

      const clients = this.state.getWebSockets("client");
      const now = Date.now();
      let closedAny = false;
      for (const c of clients) {
        if (c.readyState !== WS_READY_STATE_OPEN) {
          this.clearClientTimer(c);
          continue;
        }
        if (this.isClientExpired(c, now)) {
          this.closeClientSocket(c, 4001, "Session expired — reconnect");
          closedAny = true;
          continue;
        }
        try {
          c.send(msg.payload);
        } catch {
          this.closeClientSocket(c, 1011, "Client send failed");
          closedAny = true;
        }
      }
      if (closedAny) {
        this.notifyAgentClientCount();
      }
    }
  }

  async webSocketClose(ws: WebSocket, _code: number, _reason: string): Promise<void> {
    const tags = this.state.getTags(ws);
    if (tags.includes("client")) {
      this.clearClientTimer(ws);
      this.notifyAgentClientCount();
    } else if (tags.includes("agent")) {
      if (!this.getAgentSocket(ws)) {
        this.drainPending("Laptop agent disconnected");
        this.closeAllClients(1012, "Laptop agent disconnected");
      }
    }
  }

  async webSocketError(ws: WebSocket, _error: unknown): Promise<void> {
    const tags = this.state.getTags(ws);
    this.clearClientTimer(ws);
    try {
      ws.close(1011, "WebSocket error");
    } catch {}
    if (tags.includes("client")) {
      this.notifyAgentClientCount();
    } else if (tags.includes("agent")) {
      if (!this.getAgentSocket(ws)) {
        this.drainPending("Laptop agent connection error");
        this.closeAllClients(1012, "Laptop agent disconnected");
      }
    }
  }
}

export function toBase64(bytes: Uint8Array): string {
  if (bytes.length === 0) return "";
  const chunkSize = 0x4000; // 16 KiB chunks avoid quadratic concatenation and stack limits.
  const parts: string[] = [];
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const chunk = bytes.subarray(i, Math.min(i + chunkSize, bytes.length));
    parts.push(String.fromCharCode(...chunk));
  }
  return btoa(parts.join(""));
}

export function fromBase64(b64: string, maxBytes: number): Uint8Array | null {
  if (typeof b64 !== "string") return null;
  if (b64.length === 0) return new Uint8Array(0);
  const maxB64Len = Math.ceil(maxBytes / 3) * 4;
  if (b64.length > maxB64Len || b64.length % 4 !== 0) return null;
  if (!BASE64_RE.test(b64)) return null;
  try {
    const bin = atob(b64);
    if (bin.length > maxBytes) return null;
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) {
      out[i] = bin.charCodeAt(i);
    }
    return out;
  } catch {
    return null;
  }
}
