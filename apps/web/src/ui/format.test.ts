import { describe, expect, it } from "vitest";
import { ageYears, clock, speedLabel } from "./format";

describe("format", () => {
  it("formats world clock", () => {
    expect(clock(0)).toBe("00:00");
    expect(clock(13 * 60 + 5)).toBe("13:05");
  });
  it("derives age from logical ticks", () => {
    expect(ageYears(-20 * 365 * 1440, 0, 1440)).toBe(20);
    expect(ageYears(-20 * 365 * 1440, 365 * 1440, 1440)).toBe(21);
  });
  it("labels speed", () => {
    expect(speedLabel(100, false)).toBe("100x");
    expect(speedLabel(0.5, false)).toBe("0.50x");
    expect(speedLabel(1, true)).toBe("max speed");
  });
});
