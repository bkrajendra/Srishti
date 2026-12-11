import type { EntityId, HistoryEvent, Season, WorldStatus } from "../net/protocol";
import { isNotable } from "./narrate";

/** Sound and look of an on-screen notice. One short sound per kind (public/audio/ui/). */
export type AlertKind = "dawn" | "night" | "season" | "achievement" | "chronicle" | "milestone" | "loss";

export interface Alert {
  kind: AlertKind;
  /** World-level milestones take the centred banner; everything else is a toast. */
  banner: boolean;
  text: string;
  /** Short heading for a banner. */
  title?: string;
  /** Who or what the notice is about, so clicking it can select them. */
  subject?: EntityId;
}

const ACHIEVEMENTS = new Set<HistoryEvent["kind"]>([
  "born", "matured", "pair_bonded", "hunted", "drove_off", "role_recognised", "structure_completed", "tamed", "taught", "discovered",
  "insight", "studied",
]);
const LOSSES = new Set<HistoryEvent["kind"]>([
  "died", "fought", "raided", "knowledge_lost", "settlement_abandoned", "leadership_ended", "structure_ruined", "field_went_wild",
]);

/** The person or thing an event is mainly about, if it has one. */
export function subjectOf(e: HistoryEvent): EntityId | undefined {
  switch (e.kind) {
    case "pair_bonded":
    case "quarrelled":
      return e.a;
    case "hunted":
      return e.hunter;
    case "taught":
      return e.teacher;
    case "leader_elected":
    case "leadership_ended":
    case "priority_chosen":
      return e.leader;
    case "faction_left":
      return e.head;
    case "ritual_held":
      return e.host;
    case "leadership_proposed":
      return e.proposer;
    case "stole":
      return e.thief;
    case "fought":
      return e.killed ?? e.a;
    case "succeeded":
      return e.to;
    case "hearing_held":
      return e.accused;
    case "school_founded":
      return e.teacher;
    case "rule_declared":
      return e.by;
    case "drove_off":
      return e.prey;
    case "raided":
      return e.raiders[0];
    case "cared":
      return e.carer;
    case "harvested":
      return e.entity;
    default:
      return "entity" in e && typeof e.entity === "number" ? e.entity : undefined;
  }
}

/** A world-level first worth stopping for: the centred banner. */
function milestoneTitle(e: HistoryEvent): string | undefined {
  switch (e.kind) {
    case "settlement_founded":
      return "A settlement is born";
    case "leader_elected":
      return "A leader is chosen";
    case "market_recognised":
      return "A market place";
    case "money_emerged":
      return "Money has emerged";
    case "discovered":
      return e.first_in_world ? "A first for this world" : undefined;
    case "stance_changed":
      return e.stance === "allied" ? "An alliance" : undefined;
    case "war_began":
      return "War";
    case "federation_formed":
      return "A federation";
    case "governance_changed":
      return e.form === "hereditary" ? "A ruling family" : e.form === "council" ? "A council" : undefined;
    case "peace_made":
      return "Peace";
    case "studied":
      return e.recovered ? "A lost craft recovered" : undefined;
    default:
      return undefined;
  }
}

/** How a history event is announced, or null when it stays in the feed only. */
export function classifyEvent(e: HistoryEvent, text: string): Alert | null {
  if (!isNotable(e)) return null;
  const subject = subjectOf(e);
  const title = milestoneTitle(e);
  if (title) return { kind: "milestone", banner: true, title, text, subject };
  if (e.kind === "hunted" && !e.success) return { kind: "loss", banner: false, text, subject };
  if (ACHIEVEMENTS.has(e.kind)) return { kind: "achievement", banner: false, text, subject };
  if (LOSSES.has(e.kind)) return { kind: "loss", banner: false, text, subject };
  return { kind: "chronicle", banner: false, text, subject };
}

const SEASON_TEXT: Record<Season, string> = {
  spring: "Spring has come",
  summer: "Summer is here",
  autumn: "Autumn sets in",
  winter: "Winter has come",
};

/** Real seconds one world day lasts at the current speed; Infinity when paused. */
export function realDaySeconds(s: WorldStatus): number {
  if (s.paused) return Infinity;
  if (s.max_speed) return 0;
  const tps = s.base_ticks_per_second * s.speed;
  return tps > 0 ? s.ticks_per_day / tps : Infinity;
}

/** Dawn and nightfall notices only when a day lasts at least this long, or they'd come every few seconds. */
export const MIN_DAY_SECONDS_FOR_CLOCK_ALERTS = 120;

/**
 * Notices from the world clock: dawn, nightfall and a new season. Compares one status to the
 * previous one, so the first status after (re)connecting announces nothing.
 */
export function clockAlerts(prev: WorldStatus | null, next: WorldStatus): Alert[] {
  if (!prev || prev.world_id !== next.world_id || next.tick < prev.tick) return [];
  const out: Alert[] = [];
  if (next.season && prev.season && next.season !== prev.season) {
    const year = next.year !== undefined ? `, year ${next.year + 1}` : "";
    out.push({ kind: "season", banner: false, text: `${SEASON_TEXT[next.season]}${year}` });
  }
  if (prev.is_daylight !== next.is_daylight && realDaySeconds(next) >= MIN_DAY_SECONDS_FOR_CLOCK_ALERTS) {
    out.push(
      next.is_daylight
        ? { kind: "dawn", banner: false, text: `Dawn, day ${next.day + 1}` }
        : { kind: "night", banner: false, text: "Night falls" },
    );
  }
  return out;
}
