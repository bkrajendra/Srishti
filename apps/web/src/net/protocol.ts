// Mirror of crates/srishti-protocol and the domain types it embeds (protocol v1).
// Keep in sync with the Rust definitions; the host is the source of truth.

export const PROTOCOL_VERSION = 2;

export type EntityId = number;
export type Sex = "female" | "male";
export type Species = "deer" | "rabbit" | "boar" | "wolf";
export type ResourceKind =
  | "water" | "berries" | "wood" | "stone" | "clay" | "fibre" | "meat" | "brick" | "stone_tool"
  | "cord" | "stone_axe" | "digging_stick" | "pot"
  | "ore" | "copper" | "copper_axe" | "wheel" | "cart" | "tally_stick";
export type Terrain = "grass" | "forest" | "water" | "rock" | "clay" | "hill" | "mountain";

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
    }
  | ({ type: "structure" } & StructureState);

/** A building site or finished building. `kind` is a recipe id such as `lean_to`. */
export interface StructureState {
  kind: string;
  needed: Partial<Record<ResourceKind, number>>;
  delivered: Partial<Record<ResourceKind, number>>;
  progress: number;
  condition: number;
  capacity: number;
  complete: boolean;
  founder: EntityId;
  builders: EntityId[];
  /** Shared store contents and capacity (zero for shelters). */
  stock?: Partial<Record<ResourceKind, number>>;
  store_capacity?: number;
  /** A planted field's crop. */
  crop?: Crop;
  /** Animals a pen keeps; absent for other buildings. */
  pen_capacity?: number;
  /** A store's ledger: food each person put in and took out (M5e). */
  given?: [EntityId, number][];
  taken?: [EntityId, number][];
  /** Crafts marked into a records building, by recipe id (M5h). */
  records?: string[];
}

export interface Crop {
  /** 0..1 towards ripeness. */
  growth: number;
  /** Berries left to pick; zero while growing. */
  ripe: number;
  planted_tick: number;
  tended_tick: number;
  harvests: number;
}

export type Skill = "toolmaking" | "brickmaking" | "building" | "farming";
export type Skills = Record<Skill, number>;
export type KnowledgeState = "hypothesised" | "taught" | "discovered" | "reproduced" | "mastered";
export type Condition = "near_water" | "daylight" | "tool" | "at_kiln";

export interface Knowledge {
  state: KnowledgeState;
  attempts: number;
  successes: number;
  conditions: Condition[];
  since_tick: number;
}

export interface Locomotion {
  speed: number;
  target?: Position;
  idle_ticks: number;
}

export interface Needs {
  hunger: number;
  thirst: number;
  fatigue: number;
  social: number;
  safety: number;
}

export interface Vitals {
  health: number;
  illness: number;
}

export interface Emotions {
  fear: number;
  joy: number;
  sadness: number;
  anger: number;
  curiosity: number;
  affection: number;
  trust: number;
}

export interface Personality {
  curiosity: number;
  courage: number;
  empathy: number;
  aggression: number;
  patience: number;
  sociability: number;
}

export type Genome = Personality & { strength: number; endurance: number; longevity: number; fertility: number };

export interface Tie {
  affinity: number;
  trust: number;
  interactions: number;
  last_tick: number;
  help_received?: number;
  help_given?: number;
  quarrels?: number;
}

export type Role =
  | "gatherer" | "hunter" | "craftsperson" | "builder" | "teacher" | "researcher" | "farmer"
  | "healer" | "ritual_leader";
export type GoalKind =
  | "provide_family" | "master_craft" | "build_shelter" | "teach_others" | "be_with_people" | "explore"
  | "honour_belief";
export type GoalSource = "routine" | "deliberated" | "revealed";
export type MemoryKind =
  | "child_born" | "bereaved" | "partnered" | "discovered" | "was_taught" | "taught"
  | "built" | "quarrel" | "injured" | "hunted_well" | "was_helped" | "robbed" | "gathered"
  | "fought" | "saw_killing" | "drove_off";

export interface MemoryItem {
  tick: number;
  kind: MemoryKind;
  about?: EntityId;
  detail?: string;
  salience: number;
}

export interface Goal {
  kind: GoalKind;
  since_tick: number;
  source: GoalSource;
  why: string;
  target?: EntityId;
}

export type Trigger = "lead" | "bereaved" | "quarrel" | "discovered" | "reconsider";

/** The latest deliberation, accepted or not. */
export interface Thought {
  tick: number;
  trigger: Trigger;
  model: string;
  goal?: GoalKind;
  target?: EntityId;
  accepted: boolean;
  text: string;
}

export interface SocialState {
  reputation: number;
  roles: Role[];
  goal?: Goal;
  evidence: { behaviour: Partial<Record<Role, number>>; recognised_by: Partial<Record<Role, Record<string, number>>> };
  model?: string;
  thought?: Thought;
  /** The shelter they sleep under. */
  home?: EntityId;
  /** Places and dangers known, seen or heard (M5c). */
  lore?: Lore[];
  /** Words this person uses, by concept (M5c part 2). */
  lexicon?: Record<string, string>;
  /** What they believe, by name (M5d). */
  beliefs?: Record<string, Belief>;
  /** How firmly they hold each norm, 0..1 (M5d). */
  norms?: Partial<Record<Norm, number>>;
  /** A gathering they have called (M5d). */
  hosting?: Gathering;
  /** Where they are heading to start a new place with their faction (M5f). */
  bound_for?: Position;
  /** A raid they have joined (M5f). */
  raid?: { settlement: number; store: EntityId; pos: Position; until_tick: number };
}

export type Cause = "drought" | "sickness" | "death" | "predator";
export type Verdict = "warned" | "compensation" | "exile";
export type GovernanceForm = "none" | "chief" | "council" | "hereditary";
export type FightCause = "quarrel" | "grudge" | "theft" | "raid";
export type Norm = "share_with_kin" | "leave_others_stores";
export type RitualKind = "mourning" | "rite";

export interface Belief {
  cause: Cause;
  strength: number;
  since_tick: number;
}

export interface Gathering {
  kind: RitualKind;
  pos: Position;
  start_tick: number;
  until_tick: number;
  belief?: string;
  for_whom?: EntityId;
  attendees: EntityId[];
}

export type Topic = "food" | "danger";

export interface Lore {
  topic: Topic;
  pos: Position;
  about?: EntityId;
  seen_tick: number;
  /** Who told them; absent when seen with their own eyes. */
  heard_from?: EntityId;
  /** Tellings away from someone who saw it. */
  hops: number;
  confidence: number;
}

export interface Relations {
  mother: EntityId | null;
  father: EntityId | null;
  partner: EntityId | null;
  children: EntityId[];
  ties: Record<string, Tie>;
}

export type ActivityKind =
  | "idle" | "wander" | "drink" | "forage" | "eat" | "sleep" | "flee"
  | "socialise" | "hunt" | "feed" | "court" | "follow" | "graze"
  | "gather" | "craft" | "build" | "store" | "fetch" | "tend" | "harvest" | "tame" | "salvage"
  | "ritual" | "care" | "defend"
  | "experiment" | "record" | "study";

export interface Activity {
  kind: ActivityKind;
  target?: EntityId;
  since_tick: number;
  timer: number;
  reason: string;
  recipe?: string;
}

export interface Life {
  lifespan_days: number;
  generation: number;
  pregnancy?: { father: EntityId; due_tick: number };
  last_birth_tick?: number;
  stats: { meals: number; gathered: number; hunts: number; kills: number; warnings?: number; told?: number; trades?: number; food_by_trade?: number; fights?: number; defended?: number };
}

export interface HumanState {
  genome: Genome;
  personality: Personality;
  needs: Needs;
  vitals: Vitals;
  emotions: Emotions;
  inventory: { items: Partial<Record<ResourceKind, number>> };
  relations: Relations;
  activity: Activity;
  life: Life;
  skills?: Skills;
  knowledge?: Record<string, Knowledge>;
  memory?: MemoryItem[];
  social?: SocialState;
}

export interface AnimalState {
  needs: Needs;
  vitals: Vitals;
  activity: Activity;
  life: Life;
  mother?: EntityId;
  /** Present once someone has fed it by hand. */
  tame?: Tameness;
}

export interface Tameness {
  /** 0..1; above 0.3 it no longer flees people, at 1 it is tame. */
  level: number;
  keeper?: EntityId;
  pen?: EntityId;
}

export interface EntityRecord {
  id: EntityId;
  position: Position;
  body: Body;
  locomotion?: Locomotion;
  human?: HumanState;
  animal?: AnimalState;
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
  /** Year since the world began, from 0. A year is 365 days. */
  year?: number;
  season?: Season;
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
  population: Population;
  /** Population ceilings, editable by the admin. */
  max_humans?: number;
  max_animals?: number;
  intervention_mode: InterventionMode;
  influenced: boolean;
  observers: number;
  durability: Durability;
  notice: string | null;
  cognition?: CognitionStatus;
}

export interface CognitionStatus {
  enabled: boolean;
  default_model: string;
  in_flight: number;
  waiting: number;
  accepted: number;
  rejected: number;
  failed: number;
  skipped: number;
  /** Deliberations today, the population-aware daily ceiling (0 = none) and routine ones held back. */
  thoughts_today?: number;
  daily_ceiling?: number;
  held_back?: number;
  tokens_today: number;
  tokens_per_day: number;
  tokens_total: number;
  /** Model calls written to the audit log, and those dropped when the writer lagged. */
  audit_recorded?: number;
  audit_dropped?: number;
  /** Spend on priced models this calendar month (UTC "YYYY-MM"), in ₹; cap 0 = none. */
  month?: string;
  spent_month_inr?: number;
  monthly_cap_inr?: number;
  /** "config" (file or env) or "admin" (set at runtime). */
  cap_source?: string;
  /** Models tried in order after a person's own model fails. */
  fallback?: string[];
  /** Models that failed recently; resting ones are skipped for now. */
  models?: ModelHealth[];
}

export interface ModelHealth {
  id: string;
  strikes: number;
  resting_secs: number;
  last_failure?: string;
}

export type CallOutcome = "accepted" | "rejected" | "unparsable" | "timeout" | "error" | "skipped";

/** One model call from the audit log. Listings omit the prompt and reply text. */
export interface LlmCall {
  id: number;
  entity: EntityId;
  name: string;
  trigger: Trigger;
  tick: number;
  applied_tick?: number;
  wall_ms: number;
  model: string;
  provider: string;
  model_name: string;
  prompt_version: number;
  outcome: CallOutcome;
  tokens_in: number;
  tokens_out: number;
  latency_ms: number;
  goal?: GoalKind;
  target?: EntityId;
  detail: string;
  system_prompt?: string;
  user_prompt?: string;
  response?: string;
  /** Reasoning the provider returned beside the answer; not the answer itself. */
  reasoning?: string;
  /** Provider response document, kept when the reply could not be used. */
  raw_response?: string;
  /** First attempt's reply, when an unreadable reply was retried. */
  first_response?: string;
  finish_reason?: string;
  /** Requests sent: 2 when retried; 0 when never sent. Older records omit it. */
  attempts?: number;
  /** The answer text was empty and the proposal was read from the reasoning. */
  from_reasoning?: boolean;
  redacted: boolean;
  /** What the call cost in ₹ (0 for free models). */
  cost_inr?: number;
  /** The model the provider says answered, when it differs (OpenRouter routing). */
  answered_by?: string;
  /** The person's own model (or the default), when this call went to a fallback. */
  fallback_from?: string;
}

export interface CallsPage {
  calls: LlmCall[];
  next_before?: number;
}

export type Provider = "scripted" | "anthropic" | "openai" | "openrouter" | "ollama";

/** A model observers may assign. Keys and URLs stay on the server. */
export interface ModelInfo {
  id: string;
  provider: Provider;
  model: string;
  available: boolean;
  /** Priced in config; counts towards the monthly cap. */
  paid?: boolean;
  reason?: string;
  default: boolean;
}

export interface ModelsResponse {
  enabled: boolean;
  default_model: string;
  fallback?: string[];
  models: ModelInfo[];
}

export type InterventionMode = "observer" | "nature" | "deity";

export type DeathCause = "old_age" | "starvation" | "dehydration" | "illness" | "predation" | "hunted" | "injury" | "violence";

export interface Population {
  stages: Record<string, number>;
  pregnancies: number;
  max_generation: number;
  totals: {
    human_births: number;
    human_deaths: number;
    animal_births: number;
    animal_deaths: number;
    deaths_by_cause: Partial<Record<DeathCause, number>>;
  };
  structures?: Record<string, number>;
  sites?: number;
  /** Buildings fallen to ruin and not yet cleared. */
  ruins?: number;
  knowledge?: Record<string, number>;
  discoveries?: string[];
  roles?: Partial<Record<Role, number>>;
  settlements?: SettlementSummary[];
  stored_food?: number;
  /** Trade so far (M5e). */
  trade?: { exchanges: number; markets: number; money?: ResourceKind };
}

export interface SettlementSummary {
  id: number;
  name: string;
  x: number;
  y: number;
  radius: number;
  residents: number;
  structures: number;
  stored_food: number;
  founded_tick: number;
  /** Coordination pressure, 0..1. */
  pressure?: number;
  leader?: EntityId;
  /** Residents' mean trust in the leader. */
  acceptance?: number;
  priority?: GoalKind;
  /** Tick an announced election will be held. */
  election_tick?: number;
  /** Sizes of its factions, largest first (M5f). */
  factions?: number[];
  /** How it stands with each other settlement (M5f). */
  relations?: { other: number; stance: Stance; raids?: number; at_war?: boolean; grievance?: number }[];
  /** How it is governed, who shares the office and who would follow the leader (M5g). */
  form?: GovernanceForm;
  council?: EntityId[];
  heir?: EntityId;
  /** Declared rules, school teachers, people sent away, federation (M5g). */
  rules?: Norm[];
  schools?: EntityId[];
  exiled?: number;
  federation?: number;
}

export type Stance = "hostile" | "wary" | "neutral" | "friendly" | "allied";

export interface Tally {
  candidate: EntityId;
  votes: number;
}

export type Intervention =
  | { act: "drought"; days: number }
  | { act: "bounty"; days: number }
  | { act: "spawn_resource"; kind: ResourceKind; x: number; y: number }
  | { act: "spawn_animals"; species: Species; count: number; x: number; y: number }
  | { act: "message"; entity: EntityId; revelation: Revelation }
  | { act: "omen" };

/** What a dream or vision tells someone (deity mode, M5i). */
export type Revelation =
  | { type: "goal"; goal: GoalKind; target?: EntityId }
  | { type: "belief"; cause: Cause };

export interface MoverDto {
  id: EntityId;
  x: number;
  y: number;
  tx?: number;
  ty?: number;
  /** A person's or animal's current activity; absent from older hosts. */
  a?: ActivityKind;
  /** What a person has in hand or carries for that activity; absent from older hosts. */
  h?: ResourceKind;
  /** The tool a person works with for that activity; absent from older hosts. */
  t?: ResourceKind;
}

export type EventKind =
  | { kind: "world_created"; seed: number; humans: number; animals: number }
  | { kind: "resource_depleted"; entity: EntityId; resource: ResourceKind }
  | { kind: "resource_replenished"; entity: EntityId; resource: ResourceKind }
  | {
      kind: "born";
      entity: EntityId;
      name?: string;
      species?: Species;
      mother?: EntityId;
      father?: EntityId;
      generation: number;
    }
  | {
      kind: "died";
      entity: EntityId;
      name?: string;
      species?: Species;
      age_days: number;
      cause: DeathCause;
      mother?: EntityId;
      father?: EntityId;
      partner?: EntityId;
      children: EntityId[];
      meals: number;
      hunts: number;
      kills: number;
    }
  | { kind: "matured"; entity: EntityId; name: string }
  | { kind: "pair_bonded"; a: EntityId; b: EntityId }
  | { kind: "hunted"; hunter: EntityId; prey: EntityId; species: Species; success: boolean }
  | { kind: "intervened"; intervention: Intervention }
  | { kind: "intervention_mode_changed"; from: InterventionMode; to: InterventionMode }
  | { kind: "population_limit_changed"; humans: [number, number]; animals: [number, number] }
  | { kind: "discovered"; entity: EntityId; name: string; recipe: string; first_in_world: boolean }
  | { kind: "taught"; teacher: EntityId; learner: EntityId; recipe: string; faithful: boolean }
  | { kind: "knowledge_lost"; recipe: string }
  | { kind: "structure_started"; entity: EntityId; structure: string; founder: EntityId }
  | { kind: "structure_completed"; entity: EntityId; structure: string; builders: EntityId[] }
  | { kind: "quarrelled"; a: EntityId; b: EntityId }
  | { kind: "shared"; giver: EntityId; receiver: EntityId }
  | { kind: "role_recognised"; entity: EntityId; name: string; role: Role }
  | { kind: "role_lost"; entity: EntityId; name: string; role: Role }
  | { kind: "goal_adopted"; entity: EntityId; goal: GoalKind; source: GoalSource }
  | {
      kind: "deliberated";
      entity: EntityId;
      trigger: Trigger;
      model: string;
      prompt_version: number;
      goal?: GoalKind;
      target?: EntityId;
      accepted: boolean;
      text: string;
      tokens_in: number;
      tokens_out: number;
      latency_ms: number;
    }
  | { kind: "model_assigned"; entity: EntityId; model?: string }
  | { kind: "harvested"; entity: EntityId; field: EntityId; amount: number }
  | { kind: "tamed"; entity: EntityId; animal: EntityId; species: Species }
  | { kind: "slaughtered"; entity: EntityId; animal: EntityId; species: Species }
  | { kind: "field_went_wild"; field: EntityId; x: number; y: number }
  | { kind: "structure_ruined"; entity: EntityId; structure: string }
  | { kind: "ruin_cleared"; entity: EntityId; structure: string }
  | { kind: "stole"; thief: EntityId; home: EntityId; amount: number; noticed_by?: EntityId[] }
  | { kind: "belief_formed"; entity: EntityId; name: string; cause: Cause }
  | { kind: "ritual_held"; host: EntityId; ritual: RitualKind; belief?: string; for_whom?: EntityId; attendees: EntityId[] }
  | { kind: "norm_broken"; entity: EntityId; norm: Norm; seen_by: EntityId[] }
  | { kind: "cared"; carer: EntityId; patient: EntityId }
  | { kind: "exchanged"; a: EntityId; b: EntityId; gave: ResourceKind; gave_n: number; got: ResourceKind; got_n: number }
  | { kind: "market_recognised"; market: number; x: number; y: number; exchanges: number }
  | { kind: "money_emerged"; good: ResourceKind }
  | { kind: "faction_left"; settlement: number; name: string; members: EntityId[]; head: EntityId; x: number; y: number; reason: string }
  | { kind: "stance_changed"; a: number; b: number; a_name: string; b_name: string; stance: Stance }
  | { kind: "fought"; a: EntityId; b: EntityId; cause: FightCause; hurt?: EntityId[]; killed?: EntityId; witnesses?: EntityId[]; x: number; y: number }
  | { kind: "drove_off"; animal: EntityId; species: string; prey: EntityId; defenders: EntityId[]; wounded: boolean; x: number; y: number }
  | { kind: "raided"; from: number; target: number; from_name: string; target_name: string; raiders: EntityId[]; store: EntityId }
  | { kind: "rule_declared"; settlement: number; name: string; norm: Norm; by: EntityId }
  | { kind: "hearing_held"; settlement: number; name: string; accused: EntityId; judge: EntityId; norm: Norm; verdict: Verdict; returned?: number }
  | { kind: "school_founded"; settlement: number; name: string; teacher: EntityId; pupils: number }
  | { kind: "school_passed"; settlement: number; name: string; from: EntityId; to: EntityId }
  | { kind: "federation_formed"; members: number[]; names: string[] }
  | { kind: "succeeded"; settlement: number; name: string; from: EntityId; to: EntityId; reason: string }
  | { kind: "governance_changed"; settlement: number; name: string; form: GovernanceForm; reason: string }
  | { kind: "war_began"; a: number; b: number; a_name: string; b_name: string; raids: number }
  | { kind: "peace_made"; a: number; b: number; a_name: string; b_name: string }
  | { kind: "revealed"; entity: EntityId; name: string; vision: boolean; revelation: Revelation; believed: boolean; why: string }
  | { kind: "omen_seen"; during: "drought" | "bounty"; saw: number; moved: number }
  | { kind: "insight"; entity: EntityId; name: string; recipe: string; tried: ResourceKind[] }
  | { kind: "recorded"; entity: EntityId; name: string; recipe: string; records: EntityId }
  | { kind: "studied"; entity: EntityId; name: string; recipe: string; records: EntityId; recovered: boolean }
  | { kind: "animals_arrived"; species: Species; count: number; x: number; y: number }
  | { kind: "settlement_founded"; settlement: number; name: string; x: number; y: number; residents: number; structures: number }
  | { kind: "settlement_abandoned"; settlement: number; name: string; reason: string }
  | { kind: "leadership_proposed"; settlement: number; name: string; proposer: EntityId; pressure: number; election_tick: number; reason: string }
  | { kind: "leader_elected"; settlement: number; name: string; leader: EntityId; voters: number; tally: Tally[] }
  | { kind: "leadership_ended"; settlement: number; name: string; leader: EntityId; reason: string }
  | { kind: "priority_chosen"; settlement: number; name: string; leader: EntityId; priority: GoalKind; text: string };

export type HistoryEvent = { seq: number; tick: number } & EventKind;

export type ServerMessage =
  | { type: "snapshot"; status: WorldStatus; terrain: TerrainGrid; entities: EntityRecord[] }
  | {
      type: "frame";
      tick: number;
      /** Movers in view that changed since this observer's last frame; all in view when `full`. */
      movers: MoverDto[];
      resources?: [EntityId, number][];
      /** Entities that appeared or changed shape: replace any copy held. */
      spawned?: EntityRecord[];
      despawned?: EntityId[];
      full?: boolean;
    }
  | { type: "status"; status: WorldStatus }
  | { type: "event"; event: HistoryEvent }
  | { type: "error"; message: string };

export type Envelope = ServerMessage & { v: number; world_id: string; seq: number };

export type ClientMessage =
  | { type: "ping" }
  | { type: "resync" }
  /** The part of the map in view, in tiles; frames leave out movers well outside it. */
  | { type: "view"; x0: number; y0: number; x1: number; y1: number };

export interface RuntimeState {
  tick: number;
  paused: boolean;
  speed: number;
  max_speed: boolean;
}

export type Season = "spring" | "summer" | "autumn" | "winter";
