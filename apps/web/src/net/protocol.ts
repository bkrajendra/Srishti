// Mirror of crates/srishti-protocol and the domain types it embeds (protocol v1).
// Keep in sync with the Rust definitions; the host is the source of truth.

export const PROTOCOL_VERSION = 1;

export type EntityId = number;
export type Sex = "female" | "male";
export type Species = "deer" | "rabbit" | "boar" | "wolf";
export type ResourceKind = "water" | "berries" | "wood" | "stone" | "clay" | "fibre";
export type Terrain = "grass" | "forest" | "water" | "rock" | "clay" | "hill";

export interface Position {
  x: number;
  y: number;
}

export type Body =
  | { type: "human"; name: string; sex: Sex; birth_tick: number }
  | { type: "animal"; species: Species; sex: Sex; birth_tick: number }
  | {
      type: "resource";
      kind: ResourceKind;
      quantity: number;
      capacity: number;
      regen_per_day: number;
      depleted: boolean;
    };

export interface Locomotion {
  speed: number;
  target?: Position;
  idle_ticks: number;
}

export interface EntityRecord {
  id: EntityId;
  position: Position;
  body: Body;
  locomotion?: Locomotion;
}

export interface TerrainGrid {
  width: number;
  height: number;
  tiles: Terrain[];
  elevation: number[];
}

export type DurabilityState = "pending" | "durable" | "degraded" | "failed";

export interface Durability {
  state: DurabilityState;
  backend: string;
  last_checkpoint_tick: number | null;
  last_checkpoint_wall_ms: number | null;
  last_checkpoint_duration_ms: number | null;
  last_error: string | null;
}

export interface WorldStatus {
  world_id: string;
  name: string;
  seed: number;
  sim_version: string;
  tick: number;
  day: number;
  minute_of_day: number;
  is_daylight: boolean;
  paused: boolean;
  speed: number;
  max_speed: boolean;
  ticks_per_day: number;
  base_ticks_per_second: number;
  measured_ticks_per_second: number;
  dropped_ticks: number;
  humans: number;
  animals: Record<string, number>;
  resources: Record<string, number>;
  observers: number;
  durability: Durability;
  notice: string | null;
}

export interface MoverDto {
  id: EntityId;
  x: number;
  y: number;
  tx?: number;
  ty?: number;
}

export type EventKind =
  | { kind: "world_created"; seed: number; humans: number; animals: number }
  | { kind: "resource_depleted"; entity: EntityId; resource: ResourceKind }
  | { kind: "resource_replenished"; entity: EntityId; resource: ResourceKind };

export type HistoryEvent = { seq: number; tick: number } & EventKind;

export type ServerMessage =
  | { type: "snapshot"; status: WorldStatus; terrain: TerrainGrid; entities: EntityRecord[] }
  | { type: "frame"; tick: number; movers: MoverDto[]; resources?: [EntityId, number][] }
  | { type: "status"; status: WorldStatus }
  | { type: "event"; event: HistoryEvent }
  | { type: "error"; message: string };

export type Envelope = ServerMessage & { v: number; world_id: string; seq: number };

export type ClientMessage = { type: "ping" } | { type: "resync" };

export interface RuntimeState {
  tick: number;
  paused: boolean;
  speed: number;
  max_speed: boolean;
}
