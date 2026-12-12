import type { ClientMessage, Envelope, ServerMessage } from "./protocol";
import { PROTOCOL_VERSION } from "./protocol";
import type { ConnectionState } from "../state/store";

export interface StreamHandlers {
  onMessage: (msg: ServerMessage) => void;
  onConnection: (state: ConnectionState) => void;
}

/**
 * Observer connection to the host. Reconnects with capped exponential backoff and always
 * starts from a fresh snapshot (the host sends one first on every connection), so a missed
 * frame or a long disconnect never leaves the view inconsistent. Closing this connection has
 * no effect on the world.
 */
export class WorldStream {
  private ws: WebSocket | null = null;
  private attempt = 0;
  private lastSeq = 0;
  private stopped = false;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setInterval> | null = null;

  constructor(
    private readonly url: string,
    private readonly handlers: StreamHandlers,
  ) {}

  start(): void {
    this.stopped = false;
    this.open();
  }

  stop(): void {
    this.stopped = true;
    if (this.retryTimer) clearTimeout(this.retryTimer);
    if (this.pingTimer) clearInterval(this.pingTimer);
    this.ws?.close(1000, "observer closed");
    this.ws = null;
  }

  resync(): void {
    this.send({ type: "resync" });
  }

  /** Tell the host which part of the map is in view (tiles). */
  view(x0: number, y0: number, x1: number, y1: number): void {
    this.send({ type: "view", x0, y0, x1, y1 });
  }

  private send(msg: ClientMessage): void {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(msg));
  }

  private open(): void {
    this.handlers.onConnection({ kind: "connecting", attempt: this.attempt });
    const ws = new WebSocket(this.url);
    this.ws = ws;
    this.lastSeq = 0;

    ws.onopen = () => {
      this.attempt = 0;
      this.handlers.onConnection({ kind: "connected", since: Date.now() });
      this.pingTimer = setInterval(() => this.send({ type: "ping" }), 20_000);
    };

    ws.onmessage = (ev: MessageEvent<string>) => {
      let env: Envelope;
      try {
        env = JSON.parse(ev.data) as Envelope;
      } catch {
        return;
      }
      if (env.v !== PROTOCOL_VERSION) {
        this.handlers.onMessage({ type: "error", message: `unsupported protocol v${env.v}` });
        return;
      }
      if (this.lastSeq !== 0 && env.seq !== this.lastSeq + 1 && env.type !== "snapshot") {
        // A gap should not happen over one socket; resync to be safe.
        this.resync();
      }
      this.lastSeq = env.seq;
      this.handlers.onMessage(env);
    };

    ws.onclose = (ev) => {
      if (this.pingTimer) clearInterval(this.pingTimer);
      if (this.stopped || this.ws !== ws) return;
      this.attempt += 1;
      const retryInMs = Math.min(10_000, 500 * 2 ** Math.min(this.attempt - 1, 5)) + Math.random() * 250;
      this.handlers.onConnection({
        kind: "disconnected",
        attempt: this.attempt,
        retryInMs,
        reason: ev.reason || `code ${ev.code}`,
      });
      this.retryTimer = setTimeout(() => this.open(), retryInMs);
    };
  }
}

export function streamUrl(): string {
  const proto = location.protocol === "https:" ? "wss:" : "ws:";
  return `${proto}//${location.host}/v1/world/stream`;
}
