import type { Terrain, TerrainGrid } from "../net/protocol";
import { SNOW_COLOUR, SNOW_LINE_M, TERRAIN_COLOURS } from "./palette";

/** Vertical exaggeration: elevation metres to scene units (1 unit = 1 tile = 10 m). */
const HEIGHT_SCALE = 0.05;
const WATER_DEPTH = 0.25;

/**
 * Corner height field derived from tile elevations. Each tile renders as a flat-coloured
 * quad whose corners are shared with its neighbours, so the surface is continuous.
 */
export class HeightField {
  readonly w: number;
  readonly h: number;
  readonly corners: Float32Array;

  constructor(grid: TerrainGrid) {
    this.w = grid.width;
    this.h = grid.height;
    const tileH = (x: number, y: number): number | null => {
      if (x < 0 || y < 0 || x >= grid.width || y >= grid.height) return null;
      const i = y * grid.width + x;
      const base = (grid.elevation[i] ?? 0) * HEIGHT_SCALE;
      return grid.tiles[i] === "water" ? base - WATER_DEPTH : base;
    };
    this.corners = new Float32Array((this.w + 1) * (this.h + 1));
    for (let cy = 0; cy <= this.h; cy++) {
      for (let cx = 0; cx <= this.w; cx++) {
        let sum = 0;
        let n = 0;
        for (const [dx, dy] of [
          [-1, -1],
          [0, -1],
          [-1, 0],
          [0, 0],
        ] as const) {
          const v = tileH(cx + dx, cy + dy);
          if (v !== null) {
            sum += v;
            n++;
          }
        }
        this.corners[cy * (this.w + 1) + cx] = n ? sum / n : 0;
      }
    }
  }

  corner(cx: number, cy: number): number {
    return this.corners[cy * (this.w + 1) + cx] ?? 0;
  }

  /**
   * Height of the rendered surface at a continuous tile-space position. Each tile quad is
   * drawn as two triangles split along the (x,y)-(x+1,y+1) diagonal, so interpolate on the
   * same triangle; bilinear blending would float above or sink below the drawn mesh.
   */
  at(x: number, y: number): number {
    const cx = Math.min(Math.max(x, 0), this.w - 1e-3);
    const cy = Math.min(Math.max(y, 0), this.h - 1e-3);
    const x0 = Math.floor(cx);
    const y0 = Math.floor(cy);
    const tx = cx - x0;
    const ty = cy - y0;
    const a = this.corner(x0, y0);
    const b = this.corner(x0 + 1, y0);
    const c = this.corner(x0, y0 + 1);
    const d = this.corner(x0 + 1, y0 + 1);
    return tx >= ty ? a + (b - a) * tx + (d - b) * ty : a + (c - a) * ty + (d - c) * tx;
  }

  /**
   * Closed loop of points on a circle that hugs the terrain, `lift` units above the surface.
   * Sampled about every `step` tiles so chords between points stay close to the surface.
   */
  ring(cx: number, cy: number, radius: number, lift: number, step = 0.25): [number, number, number][] {
    const n = Math.max(24, Math.ceil((2 * Math.PI * radius) / step));
    const pts: [number, number, number][] = [];
    for (let i = 0; i <= n; i++) {
      const a = (i / n) * 2 * Math.PI;
      const x = cx + Math.cos(a) * radius;
      const y = cy + Math.sin(a) * radius;
      pts.push([x, this.at(x, y) + lift, y]);
    }
    return pts;
  }
}

/** Small deterministic per-tile tint so large areas do not look flat. */
export function tint(x: number, y: number): number {
  let h = (x * 374761393 + y * 668265263) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return 0.92 + ((h >>> 0) % 1000) / 1000 * 0.16;
}

/**
 * Flat colour for one tile: its terrain colour, lightened with height so ridges and valley
 * floors read at a glance, and snow on the highest mountain tops.
 */
export function tileColour(kind: Terrain, elevation: number, x: number, y: number): [number, number, number] {
  if (kind === "mountain" && elevation >= SNOW_LINE_M) return SNOW_COLOUR;
  const base = TERRAIN_COLOURS[kind] ?? TERRAIN_COLOURS.grass;
  const lift = kind === "water" ? 1 : 0.88 + Math.min(Math.max(elevation, 0), 320) / 320 * 0.3;
  const f = tint(x, y) * lift;
  return [Math.min(base[0] * f, 1), Math.min(base[1] * f, 1), Math.min(base[2] * f, 1)];
}
