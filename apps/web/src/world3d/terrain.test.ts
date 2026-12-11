import { describe, expect, it } from "vitest";
import { HeightField, tileColour, tint } from "./terrain";
import { SNOW_COLOUR } from "./palette";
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

  it("follows the rendered triangles, not a bilinear patch", () => {
    const hf = new HeightField(grid);
    const [a, b, c, d] = [hf.corner(0, 0), hf.corner(1, 0), hf.corner(0, 1), hf.corner(1, 1)];
    // On the diagonal both triangles agree.
    expect(hf.at(0.5, 0.5)).toBeCloseTo((a + d) / 2);
    // Upper triangle (tx >= ty) is the plane through a, b, d.
    expect(hf.at(0.75, 0.25)).toBeCloseTo(a + (b - a) * 0.75 + (d - b) * 0.25);
    // Lower triangle is the plane through a, c, d.
    expect(hf.at(0.25, 0.75)).toBeCloseTo(a + (c - a) * 0.75 + (d - c) * 0.25);
  });

  it("builds a closed ring that stays a fixed lift above the surface", () => {
    const hf = new HeightField(grid);
    const pts = hf.ring(1, 1, 0.8, 0.15);
    expect(pts[0]![0]).toBeCloseTo(pts[pts.length - 1]![0]);
    expect(pts[0]![2]).toBeCloseTo(pts[pts.length - 1]![2]);
    for (const [x, y, z] of pts) {
      expect(Math.hypot(x - 1, z - 1)).toBeCloseTo(0.8);
      expect(y - hf.at(x, z)).toBeCloseTo(0.15);
    }
  });

  it("tints deterministically within bounds", () => {
    expect(tint(3, 4)).toBe(tint(3, 4));
    expect(tint(3, 4)).toBeGreaterThanOrEqual(0.92);
    expect(tint(3, 4)).toBeLessThanOrEqual(1.08);
  });
});

describe("tileColour", () => {
  it("caps high mountains with snow and keeps lower ones rocky", () => {
    expect(tileColour("mountain", 300, 0, 0)).toEqual(SNOW_COLOUR);
    expect(tileColour("mountain", 200, 0, 0)).not.toEqual(SNOW_COLOUR);
  });

  it("lightens land with height but not water", () => {
    const low = tileColour("grass", 10, 3, 4);
    const high = tileColour("grass", 150, 3, 4);
    expect(high[1]).toBeGreaterThan(low[1]);
    expect(tileColour("water", 10, 3, 4)).toEqual(tileColour("water", 150, 3, 4));
  });
});
