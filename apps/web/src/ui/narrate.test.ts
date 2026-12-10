import { describe, expect, it } from "vitest";
import type { HistoryEvent } from "../net/protocol";
import { isNotable, narrate } from "./narrate";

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
