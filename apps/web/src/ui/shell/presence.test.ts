import { describe, expect, it } from "vitest";
import { nextPresence } from "./presence";

describe("panel presence", () => {
  it("fades ambient panels after stillness and everything when the pointer leaves", () => {
    expect(nextPresence("awake", "idle", true)).toBe("asleep");
    expect(nextPresence("awake", "leave", true)).toBe("away");
    expect(nextPresence("asleep", "blur", true)).toBe("away");
  });
  it("stays away until the viewer comes back, then wakes on any activity", () => {
    expect(nextPresence("away", "idle", true)).toBe("away");
    expect(nextPresence("away", "activity", true)).toBe("awake");
    expect(nextPresence("asleep", "activity", true)).toBe("awake");
  });
  it("never hides when auto-hide is off", () => {
    for (const e of ["idle", "leave", "blur", "activity"] as const) expect(nextPresence("asleep", e, false)).toBe("awake");
  });
});
