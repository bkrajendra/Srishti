import { describe, expect, it } from "vitest";
import { HeightField, tint } from "./terrain";
import type { TerrainGrid } from "../net/protocol";

const grid: TerrainGrid = {
  width: 2,
  height: 2,
  tiles: ["grass", "grass", "water", "grass"],
  elevation: [10, 20, 10, 30],
};

describe("HeightField", () => {
  it("has continuous corners and interpolates inside tiles", () => {
    const hf = new HeightField(grid);
    expect(hf.corners.length).toBe(9);
    // Corner (0,0) touches only tile (0,0): 10 m * 0.05
    expect(hf.corner(0, 0)).toBeCloseTo(0.5);
    // Centre corner averages all four tiles; the water tile is lowered.
    expect(hf.corner(1, 1)).toBeCloseTo((0.5 + 1 + (0.5 - 0.25) + 1.5) / 4);
    expect(hf.at(1, 1)).toBeCloseTo(hf.corner(1, 1));
    expect(hf.at(-5, -5)).toBeCloseTo(hf.corner(0, 0));
  });

  it("tints deterministically within bounds", () => {
    expect(tint(3, 4)).toBe(tint(3, 4));
    expect(tint(3, 4)).toBeGreaterThanOrEqual(0.92);
    expect(tint(3, 4)).toBeLessThanOrEqual(1.08);
  });
});
