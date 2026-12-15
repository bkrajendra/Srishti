import { alertSounds } from "../audio/alerts";
import type { EntityId, EntityRecord, ServerMessage, WorldStatus } from "../net/protocol";
import { WorldStream, streamUrl } from "../net/stream";
import { useUi } from "../state/store";
import { classifyEvent, clockAlerts, type Alert } from "../ui/alerts";
import { isNotable, narrate } from "../ui/narrate";

/** Toasts closer together than this are dropped (they stay in the Events feed), so fast worlds don't flicker. */
const MIN_TOAST_GAP_MS = 600;
import type { WorldScene } from "./scene";
import { bootNote, bootStep } from "../ui/boot";

/**
 * Routes the observer stream: high-frequency state goes straight to the Babylon scene, low
 * frequency status and events go to the UI store. Keeps the latest snapshot so a scene that
 * mounts later (or remounts) starts from a consistent state.
 */
export class WorldController {
  private scene: WorldScene | null = null;
  private lastSnapshot: Extract<ServerMessage, { type: "snapshot" }> | null = null;
  private readonly stream = new WorldStream(streamUrl(), {
    onConnection: (c) => {
      useUi.getState().setConnection(c);
      if (c.kind === "connected") {
        bootStep("connect");
        bootNote("");
      } else if (c.kind === "disconnected") bootNote("Can't reach the world yet. Retrying...");
    },
    onMessage: (m) => this.route(m),
  });
  private readonly names = new Map<EntityId, string>();
  /** Where buildings and resources stand, from the latest snapshot. */
  private readonly places = new Map<EntityId, { x: number; y: number }>();
  /** Kind of each building or building site, for the settlement card. */
  private readonly kinds = new Map<EntityId, string>();
  /** Living people by id, for the roster. */
  private readonly humans = new Map<EntityId, string>();
  private resyncAt = 0;
  /** Last status seen, to notice dawn, nightfall and a new season. Reset by each snapshot. */
  private clock: WorldStatus | null = null;
  private lastToastAt = 0;

  start(): void {
    this.stream.start();
  }

  stop(): void {
    this.stream.stop();
  }

  resync(): void {
    this.stream.resync();
  }

  attach(scene: WorldScene | null): void {
    this.scene = scene;
    if (scene && this.lastSnapshot) {
      // Frames are changes since the last one, so a scene mounted later starts from the
      // last snapshot and asks for a fresh one to catch up.
      scene.applySnapshot(this.lastSnapshot);
      this.requestResync();
    }
  }

  /** Called by the scene when the camera settles: tell the host what is in view. */
  setView(rect: { x0: number; y0: number; x1: number; y1: number }): void {
    this.stream.view(rect.x0, rect.y0, rect.x1, rect.y1);
  }

  focus(id: EntityId): void {
    this.scene?.focus(id);
  }

  private requestResync(): void {
    const now = performance.now();
    if (now - this.resyncAt < 2000) return;
    this.resyncAt = now;
    this.stream.resync();
  }

  private learn(e: EntityRecord): void {
    if (!e.locomotion) this.places.set(e.id, e.position);
    if (e.body.type === "structure") this.kinds.set(e.id, e.body.kind);
    if (e.body.type === "human") {
      this.humans.set(e.id, e.body.name);
      this.names.set(e.id, e.body.name);
    } else if (e.body.type === "animal") this.names.set(e.id, `${e.body.species} #${e.id}`);
    else this.names.set(e.id, `${e.body.kind.replaceAll("_", " ")} #${e.id}`);
  }

  private publishHumans(): void {
    const list = [...this.humans].map(([id, name]) => ({ id, name }));
    list.sort((a, b) => a.id - b.id);
    useUi.getState().setHumans(list);
  }

  /** Buildings and sites within `radius` tiles of a point, nearest first. */
  structuresNear(x: number, y: number, radius: number): { id: EntityId; kind: string }[] {
    const out: { id: EntityId; kind: string; d: number }[] = [];
    for (const [id, kind] of this.kinds) {
      const p = this.places.get(id);
      if (!p) continue;
      const d = Math.hypot(p.x - x, p.y - y);
      if (d <= radius) out.push({ id, kind, d });
    }
    return out.sort((a, b) => a.d - b.d).map(({ id, kind }) => ({ id, kind }));
  }

  /** The terrain of the last snapshot, for the minimap. */
  terrain(): Extract<ServerMessage, { type: "snapshot" }>["terrain"] | null {
    return this.lastSnapshot?.terrain ?? null;
  }

  /** The scene, for camera tools and the minimap; null before it mounts. */
  view(): WorldScene | null {
    return this.scene;
  }

  positionOf(id: EntityId): { x: number; y: number } | undefined {
    return this.places.get(id);
  }

  describe(id: EntityId): string {
    return this.names.get(id) ?? `#${id}`;
  }

  /** Puts a notice on screen and plays its sound, keeping toasts from flooding at high speed. */
  private announce(a: Alert): void {
    const now = performance.now();
    if (!a.banner) {
      if (now - this.lastToastAt < MIN_TOAST_GAP_MS) return;
      this.lastToastAt = now;
    }
    useUi.getState().pushAlert(a);
    alertSounds.play(a.kind);
  }

  private route(m: ServerMessage): void {
    const ui = useUi.getState();
    switch (m.type) {
      case "snapshot": {
        this.lastSnapshot = m;
        // Names are kept across snapshots so history can still name the dead.
        this.places.clear();
        this.kinds.clear();
        this.humans.clear();
        for (const e of m.entities) this.learn(e);
        this.publishHumans();
        ui.setStatus(m.status);
        this.clock = m.status;
        this.scene?.applySnapshot(m);
        break;
      }
      case "frame":
        // Births, deaths and new or changed buildings arrive in the frame itself (M6b).
        if (m.spawned?.length || m.despawned?.length) {
          for (const e of m.spawned ?? []) this.learn(e);
          for (const id of m.despawned ?? []) {
            this.places.delete(id);
            this.kinds.delete(id);
            this.humans.delete(id);
          }
          this.publishHumans();
          this.scene?.applyChanges(m.spawned ?? [], m.despawned ?? []);
        }
        this.scene?.applyFrame(m);
        break;
      case "status":
        for (const a of clockAlerts(this.clock, m.status)) this.announce(a);
        this.clock = m.status;
        ui.setStatus(m.status);
        this.scene?.applyStatus(m.status);
        break;
      case "event": {
        const e = m.event;
        if (e.kind === "born" && e.name) this.names.set(e.entity, e.name);
        if (isNotable(e)) {
          const text = narrate(e, (id) => this.describe(id));
          ui.pushEvent(e, text);
          const alert = classifyEvent(e, text);
          if (alert) this.announce(alert);
        }
        break;
      }
      case "error":
        console.warn("[srishti] host error:", m.message);
        break;
    }
  }
}

export const controller = new WorldController();
