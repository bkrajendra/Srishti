import { describe, expect, it } from "vitest";
import type { HistoryEvent } from "../net/protocol";
import { isNotable, narrate, recall } from "./narrate";

const who = (id: number) => ["Asha", "Devan", "Mira"][id] ?? `#${id}`;

describe("narrate", () => {
  it("describes births with parents and generation", () => {
    const e: HistoryEvent = { seq: 1, tick: 5, kind: "born", entity: 2, name: "Mira", mother: 0, father: 1, generation: 1 };
    expect(narrate(e, who)).toBe("Mira was born to Asha and Devan (generation 1)");
    expect(isNotable(e)).toBe(true);
  });

  it("describes a death as a legacy line", () => {
    const e: HistoryEvent = {
      seq: 2, tick: 9, kind: "died", entity: 0, name: "Asha", age_days: 365 * 61 + 3, cause: "old_age",
      children: [2, 3], meals: 10, hunts: 0, kills: 0,
    };
    expect(narrate(e, who)).toBe("Asha died of old age at 61, leaving 2 children");
  });

  it("keeps animal births and resource churn out of the notices", () => {
    expect(isNotable({ seq: 3, tick: 1, kind: "born", entity: 9, species: "rabbit", generation: 2 })).toBe(false);
    expect(isNotable({ seq: 4, tick: 1, kind: "resource_depleted", entity: 9, resource: "berries" })).toBe(false);
  });
});

describe("narrate making things", () => {
  it("marks world-first discoveries as notable and names the recipe", () => {
    const e: HistoryEvent = { seq: 5, tick: 1, kind: "discovered", entity: 0, name: "Asha", recipe: "brick", first_in_world: true };
    expect(narrate(e, who)).toBe("Asha worked out how to make sun-dried bricks, a first for this world");
    expect(isNotable(e)).toBe(true);
    expect(isNotable({ ...e, first_in_world: false })).toBe(false);
  });

  it("describes teaching and finished buildings", () => {
    const taught: HistoryEvent = { seq: 6, tick: 1, kind: "taught", teacher: 0, learner: 1, recipe: "stone_tool", faithful: false };
    expect(narrate(taught, who)).toBe("Asha showed Devan how to make a stone tool, though not every detail");
    const built: HistoryEvent = { seq: 7, tick: 1, kind: "structure_completed", entity: 9, structure: "lean_to", builders: [0, 2] };
    expect(narrate(built, who)).toBe("A lean-to was finished by Asha, Mira");
  });
});

describe("narrate social life", () => {
  it("announces roles but keeps quarrels and goals out of the notices", () => {
    const role: HistoryEvent = { seq: 8, tick: 1, kind: "role_recognised", entity: 0, name: "Asha", role: "craftsperson" };
    expect(narrate(role, who)).toBe("Asha is now known as a craftsperson");
    expect(isNotable(role)).toBe(true);
    expect(isNotable({ seq: 9, tick: 1, kind: "quarrelled", a: 0, b: 1 })).toBe(false);
    expect(isNotable({ seq: 10, tick: 1, kind: "goal_adopted", entity: 0, goal: "explore", source: "routine" })).toBe(false);
  });

  it("recalls memories in plain words", () => {
    expect(recall({ tick: 1, kind: "bereaved", about: 1, salience: 0.8 }, who)).toBe("losing Devan");
    expect(recall({ tick: 1, kind: "discovered", detail: "brick", salience: 0.6 }, who)).toBe("first making sun-dried bricks");
  });
});
