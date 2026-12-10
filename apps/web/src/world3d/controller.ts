import type { EntityId, ServerMessage } from "../net/protocol";
import { WorldStream, streamUrl } from "../net/stream";
import { useUi } from "../state/store";
import type { WorldScene } from "./scene";

/**
 * Routes the observer stream: high-frequency state goes straight to the Babylon scene, low
 * frequency status and events go to the UI store. Keeps the latest snapshot so a scene that
 * mounts later (or remounts) starts from a consistent state.
 */
export class WorldController {
  private scene: WorldScene | null = null;
  private lastSnapshot: Extract<ServerMessage, { type: "snapshot" }> | null = null;
  private lastFrame: Extract<ServerMessage, { type: "frame" }> | null = null;
  private readonly stream = new WorldStream(streamUrl(), {
    onConnection: (c) => useUi.getState().setConnection(c),
    onMessage: (m) => this.route(m),
  });
  private readonly names = new Map<EntityId, string>();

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
      scene.applySnapshot(this.lastSnapshot);
      if (this.lastFrame) scene.applyFrame(this.lastFrame);
    }
  }

  focus(id: EntityId): void {
    this.scene?.focus(id);
  }

  describe(id: EntityId): string {
    return this.names.get(id) ?? `#${id}`;
  }

  private route(m: ServerMessage): void {
    const ui = useUi.getState();
    switch (m.type) {
      case "snapshot": {
        this.lastSnapshot = m;
        this.lastFrame = null;
        this.names.clear();
        const humans: { id: EntityId; name: string }[] = [];
        for (const e of m.entities) {
          if (e.body.type === "human") {
            humans.push({ id: e.id, name: e.body.name });
            this.names.set(e.id, e.body.name);
          } else if (e.body.type === "animal") this.names.set(e.id, `${e.body.species} #${e.id}`);
          else this.names.set(e.id, `${e.body.kind} #${e.id}`);
        }
        ui.setHumans(humans);
        ui.setStatus(m.status);
        this.scene?.applySnapshot(m);
        break;
      }
      case "frame":
        this.lastFrame = m;
        this.scene?.applyFrame(m);
        break;
      case "status":
        ui.setStatus(m.status);
        this.scene?.applyStatus(m.status);
        break;
      case "event": {
        const e = m.event;
        const text =
          e.kind === "world_created"
            ? `World created (seed ${e.seed}) with ${e.humans} humans and ${e.animals} animals`
            : e.kind === "resource_depleted"
              ? `${this.describe(e.entity)} was exhausted`
              : `${this.describe(e.entity)} grew back`;
        ui.pushEvent(e, text);
        break;
      }
      case "error":
        console.warn("[srishti] host error:", m.message);
        break;
    }
  }
}

export const controller = new WorldController();
