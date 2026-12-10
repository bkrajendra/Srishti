import type { TerrainGrid } from "../net/protocol";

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

  /** Bilinear height at a continuous tile-space position. */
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
    return (a * (1 - tx) + b * tx) * (1 - ty) + (c * (1 - tx) + d * tx) * ty;
  }
}

/** Small deterministic per-tile tint so large areas do not look flat. */
export function tint(x: number, y: number): number {
  let h = (x * 374761393 + y * 668265263) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return 0.92 + ((h >>> 0) % 1000) / 1000 * 0.16;
}
