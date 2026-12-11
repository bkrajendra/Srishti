import { describe, expect, it } from "vitest";
import { ageYears, clock, lifeStage, pct, rupees, speedLabel } from "./format";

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

describe("life", () => {
  it("names stages like the simulation", () => {
    expect([0, 3, 12, 16, 55].map(lifeStage)).toEqual(["infant", "child", "adolescent", "adult", "elder"]);
    expect(pct(0.456)).toBe("46%");
    expect(pct(2)).toBe("100%");
  });
});

describe("rupees", () => {
  it("keeps paise for amounts and two digits for tiny call costs", () => {
    expect(rupees(0)).toBe("₹0");
    expect(rupees(123456.5)).toBe("₹1,23,456.50");
    expect(rupees(0.000123)).toBe("₹0.00012");
    expect(rupees(0.5)).toBe("₹0.5");
    expect(rupees(0.00000012)).toBe("<₹0.0001");
  });
});
