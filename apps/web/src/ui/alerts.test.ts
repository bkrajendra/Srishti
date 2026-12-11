import { describe, expect, it } from "vitest";
import type { HistoryEvent, WorldStatus } from "../net/protocol";
import { classifyEvent, clockAlerts, subjectOf } from "./alerts";

const ev = (e: Record<string, unknown>) => ({ seq: 1, tick: 10, ...e }) as unknown as HistoryEvent;

const status = (over: Partial<WorldStatus>): WorldStatus =>
  ({
    world_id: "w",
    tick: 100,
    day: 3,
    year: 0,
    season: "spring",
    is_daylight: true,
    paused: false,
    speed: 1,
    max_speed: false,
    ticks_per_day: 1440,
    base_ticks_per_second: 1,
    ...over,
  }) as WorldStatus;

describe("classifyEvent", () => {
  it("puts world firsts in the banner", () => {
    const a = classifyEvent(ev({ kind: "settlement_founded", settlement: 1, name: "Asha", x: 0, y: 0, residents: 6, structures: 3 }), "t");
    expect(a).toMatchObject({ kind: "milestone", banner: true, title: "A settlement is born" });
    const d = classifyEvent(ev({ kind: "discovered", entity: 4, name: "Ira", recipe: "pot", first_in_world: true }), "t");
    expect(d).toMatchObject({ kind: "milestone", banner: true, subject: 4 });
  });

  it("toasts personal achievements and losses", () => {
    expect(classifyEvent(ev({ kind: "role_recognised", entity: 2, name: "Ira", role: "healer" }), "t")).toMatchObject({ kind: "achievement", banner: false, subject: 2 });
    expect(classifyEvent(ev({ kind: "died", entity: 2, name: "Ira", age_days: 9000, cause: "old_age", children: [], meals: 0, hunts: 0, kills: 0 }), "t")).toMatchObject({ kind: "loss" });
    expect(classifyEvent(ev({ kind: "hunted", hunter: 3, prey: 9, species: "boar", success: false }), "t")).toMatchObject({ kind: "loss", subject: 3 });
    expect(classifyEvent(ev({ kind: "faction_left", settlement: 1, name: "Asha", members: [1, 2], head: 1, x: 0, y: 0, reason: "r" }), "t")).toMatchObject({ kind: "chronicle", subject: 1 });
  });

  it("ignores routine events", () => {
    expect(classifyEvent(ev({ kind: "shared", giver: 1, receiver: 2 }), "t")).toBeNull();
    expect(classifyEvent(ev({ kind: "died", entity: 7, species: "deer", age_days: 1, cause: "hunted", children: [], meals: 0, hunts: 0, kills: 0 }), "t")).toBeNull();
  });

  it("finds the subject of multi-party events", () => {
    expect(subjectOf(ev({ kind: "pair_bonded", a: 5, b: 6 }))).toBe(5);
    expect(subjectOf(ev({ kind: "money_emerged", good: "cord" }))).toBeUndefined();
  });
});

describe("clockAlerts", () => {
  it("says nothing on the first status or a new world", () => {
    expect(clockAlerts(null, status({}))).toEqual([]);
    expect(clockAlerts(status({ world_id: "a", is_daylight: false }), status({ world_id: "b" }))).toEqual([]);
  });

  it("announces dawn, nightfall and seasons", () => {
    expect(clockAlerts(status({ is_daylight: false }), status({ is_daylight: true }))).toEqual([{ kind: "dawn", banner: false, text: "Dawn, day 4" }]);
    expect(clockAlerts(status({}), status({ is_daylight: false }))[0]?.kind).toBe("night");
    const s = clockAlerts(status({ season: "autumn" }), status({ season: "winter", year: 1 }));
    expect(s).toEqual([{ kind: "season", banner: false, text: "Winter has come, year 2" }]);
  });

  it("skips dawn and night when days fly by, but keeps seasons", () => {
    const fast = { speed: 100 };
    expect(clockAlerts(status({ ...fast, is_daylight: false }), status({ ...fast }))).toEqual([]);
    expect(clockAlerts(status({ max_speed: true, season: "spring" }), status({ max_speed: true, season: "summer", is_daylight: false }))).toHaveLength(1);
  });

  it("announces killings, wars and drive-offs, not scuffles (M5f)", () => {
    expect(classifyEvent(ev({ kind: "fought", a: 1, b: 2, cause: "quarrel", hurt: [2], x: 0, y: 0 }), "t")).toBeNull();
    expect(classifyEvent(ev({ kind: "fought", a: 1, b: 2, cause: "grudge", killed: 2, x: 0, y: 0 }), "t")).toMatchObject({ kind: "loss", subject: 2 });
    expect(classifyEvent(ev({ kind: "war_began", a: 1, b: 2, a_name: "A", b_name: "B", raids: 3 }), "t")).toMatchObject({ kind: "milestone", banner: true, title: "War" });
    expect(classifyEvent(ev({ kind: "drove_off", animal: 9, species: "wolf", prey: 3, defenders: [1], wounded: false, x: 0, y: 0 }), "t")).toMatchObject({ kind: "achievement", subject: 3 });
  });
});
