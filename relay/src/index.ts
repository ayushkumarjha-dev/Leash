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

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const id = env.RELAY_ROOM.idFromName("default");
    const stub = env.RELAY_ROOM.get(id);

    // Agent registration requires the shared RELAY_TOKEN secret if configured.
    if (url.pathname === "/relay/agent") {
      if (env.RELAY_TOKEN) {
        const supplied = request.headers.get("X-Relay-Token") || "";
        if (supplied !== env.RELAY_TOKEN) {
          return new Response(
            JSON.stringify({ code: "RELAY_UNAUTHORIZED", message: "Invalid X-Relay-Token" }),
            { status: 401, headers: { "Content-Type": "application/json" } },
          );
        }
      }
    }

    return stub.fetch(request);
  },
};

export class RelayRoom implements DurableObject {
  private pending = new Map<
    string,
    { resolve: (resp: TunnelResponse) => void; timer: ReturnType<typeof setTimeout> }
  >();

  constructor(private readonly state: DurableObjectState) {
    // Allow hibernated WebSockets to answer text "ping" with "pong" at the edge
    // without waking this Durable Object.
    this.state.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  private getAgentSocket(): WebSocket | null {
    const agents = this.state.getWebSockets("agent");
    return agents.length > 0 ? agents[0] : null;
  }

  private notifyAgentClientCount(): void {
    const agent = this.getAgentSocket();
    if (!agent) return;
    const count = this.state.getWebSockets("client").length;
    try {
      agent.send(JSON.stringify({ type: "clients_changed", count }));
    } catch {
      // Agent socket may have closed concurrently.
    }
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);

    // 0. Health check reports true laptop agent presence (never fake "ok" when offline).
    if (url.pathname === "/health" && request.method === "GET") {
      const online = this.getAgentSocket() !== null;
      return new Response(
        JSON.stringify({
          status: online ? "ok" : "offline",
          agent_online: online,
          live_clients: this.state.getWebSockets("client").length,
        }),
        {
          status: online ? 200 : 503,
          headers: {
            "Content-Type": "application/json",
            "Cache-Control": "no-store",
          },
        },
      );
    }

    // 1. Outbound hibernatable WebSocket from Windows LeashService
    if (url.pathname === "/relay/agent" && request.headers.get("Upgrade") === "websocket") {
      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);

      for (const old of this.state.getWebSockets("agent")) {
        try {
          old.close(1000, "Replaced by newer agent session");
        } catch {}
      }

      this.state.acceptWebSocket(server, ["agent"]);
      // Inform newly connected agent whether any phone is actively watching right now.
      const count = this.state.getWebSockets("client").length;
      if (count > 0) {
        try {
          server.send(JSON.stringify({ type: "clients_changed", count }));
        } catch {}
      }

      return new Response(null, { status: 101, webSocket: client });
    }

    // 2. Live WebSocket from Android phone (/live) - verify device signature via /live-auth
    if (url.pathname === "/live" && request.headers.get("Upgrade") === "websocket") {
      const agent = this.getAgentSocket();
      if (!agent) {
        return new Response(
          JSON.stringify({
            code: "AGENT_OFFLINE",
            message: "Laptop agent is not connected to relay",
          }),
          { status: 503, headers: { "Content-Type": "application/json" } },
        );
      }

      const authHeaders: Record<string, string> = { "x-relay-auth-only": "1" };
      for (const h of ["x-device-id", "x-timestamp", "x-nonce", "x-signature"]) {
        const val = request.headers.get(h);
        if (val) authHeaders[h] = val;
      }
      const authCheck: TunnelRequest = {
        type: "http_request",
        id: crypto.randomUUID(),
        method: "GET",
        path: "/live",
        headers: authHeaders,
        body_b64: "",
      };
      try {
        const authResp = await new Promise<TunnelResponse>((resolve, reject) => {
          const timer = setTimeout(() => {
            this.pending.delete(authCheck.id);
            reject(new Error("Auth check timeout"));
          }, 8_000);
          this.pending.set(authCheck.id, { resolve, timer });
          agent.send(JSON.stringify(authCheck));
        });
        if (authResp.status !== 200) {
          return new Response(fromBase64(authResp.body_b64 || ""), {
            status: authResp.status || 401,
            headers: authResp.headers || { "Content-Type": "application/json" },
          });
        }
      } catch {
        return new Response(
          JSON.stringify({
            code: "RELAY_AUTH_FAILED",
            message: "Could not verify WebSocket signature",
          }),
          { status: 401, headers: { "Content-Type": "application/json" } },
        );
      }

      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);
      this.state.acceptWebSocket(server, ["client"]);
      this.notifyAgentClientCount();
      return new Response(null, { status: 101, webSocket: client });
    }

    // 3. Forward signed HTTP requests from Android phone to Windows LeashService
    const agent = this.getAgentSocket();
    if (!agent) {
      return new Response(
        JSON.stringify({
          code: "AGENT_OFFLINE",
          message: "Laptop agent is not connected to Cloudflare relay",
        }),
        { status: 503, headers: { "Content-Type": "application/json" } },
      );
    }

    const reqId = crypto.randomUUID();
    const bodyBytes = new Uint8Array(await request.arrayBuffer());
    const headers: Record<string, string> = {};
    request.headers.forEach((value, key) => {
      headers[key] = value;
    });

    const tunnelReq: TunnelRequest = {
      type: "http_request",
      id: reqId,
      method: request.method,
      path: url.pathname + url.search,
      headers,
      body_b64: toBase64(bodyBytes),
    };

    try {
      const tunnelResp = await new Promise<TunnelResponse>((resolve, reject) => {
        const timer = setTimeout(() => {
          this.pending.delete(reqId);
          reject(new Error("Relay timeout waiting for laptop agent"));
        }, 15_000);
        this.pending.set(reqId, { resolve, timer });
        agent.send(JSON.stringify(tunnelReq));
      });

      const respBytes = fromBase64(tunnelResp.body_b64 || "");
      return new Response(respBytes, {
        status: tunnelResp.status || 200,
        headers: tunnelResp.headers || { "Content-Type": "application/json" },
      });
    } catch (err) {
      return new Response(
        JSON.stringify({
          code: "RELAY_TIMEOUT",
          message: err instanceof Error ? err.message : "Relay failed",
        }),
        { status: 504, headers: { "Content-Type": "application/json" } },
      );
    }
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    if (typeof message !== "string") return;
    const tags = this.state.getTags(ws);
    if (!tags.includes("agent")) return;

    let msg: Record<string, unknown>;
    try {
      msg = JSON.parse(message);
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
      const clients = this.state.getWebSockets("client");
      for (const c of clients) {
        try {
          c.send(msg.payload);
        } catch {
          try {
            c.close(1011, "Client send failed");
          } catch {}
        }
      }
    }
  }

  async webSocketClose(ws: WebSocket, _code: number, _reason: string): Promise<void> {
    const tags = this.state.getTags(ws);
    if (tags.includes("client")) {
      this.notifyAgentClientCount();
    }
  }

  async webSocketError(ws: WebSocket, _error: unknown): Promise<void> {
    const tags = this.state.getTags(ws);
    try {
      ws.close(1011, "WebSocket error");
    } catch {}
    if (tags.includes("client")) {
      this.notifyAgentClientCount();
    }
  }
}

function toBase64(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin);
}

function fromBase64(b64: string): Uint8Array {
  if (!b64) return new Uint8Array(0);
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}
