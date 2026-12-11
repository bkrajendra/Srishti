import type { ResourceKind, Species, Terrain } from "../net/protocol";

// Warm, readable, stylised palette (spec 20.6). RGB in 0..1.
export const TERRAIN_COLOURS: Record<Terrain, [number, number, number]> = {
  grass: [0.47, 0.62, 0.3],
  forest: [0.24, 0.42, 0.22],
  water: [0.22, 0.46, 0.66],
  rock: [0.55, 0.53, 0.5],
  clay: [0.66, 0.45, 0.3],
  hill: [0.58, 0.56, 0.38],
  mountain: [0.48, 0.46, 0.45],
};

/** Mountain tops above this elevation (metres) are drawn snow-capped. */
export const SNOW_LINE_M = 240;
export const SNOW_COLOUR: [number, number, number] = [0.93, 0.94, 0.96];

export const RESOURCE_COLOURS: Record<ResourceKind, [number, number, number]> = {
  water: [0.3, 0.6, 0.9],
  berries: [0.62, 0.16, 0.32],
  wood: [0.16, 0.36, 0.17],
  stone: [0.62, 0.62, 0.6],
  clay: [0.72, 0.42, 0.26],
  fibre: [0.75, 0.78, 0.36],
  meat: [0.6, 0.25, 0.2],
  brick: [0.7, 0.36, 0.24],
  stone_tool: [0.5, 0.5, 0.48],
  cord: [0.7, 0.62, 0.38],
  stone_axe: [0.48, 0.46, 0.42],
  digging_stick: [0.5, 0.36, 0.2],
  pot: [0.66, 0.38, 0.24],
  ore: [0.36, 0.58, 0.5],
  copper: [0.78, 0.46, 0.26],
  copper_axe: [0.72, 0.44, 0.28],
  wheel: [0.5, 0.36, 0.22],
  cart: [0.56, 0.4, 0.24],
  tally_stick: [0.62, 0.5, 0.32],
};

/** Buildings by recipe id; unknown kinds fall back to `site`. */
export const STRUCTURE_COLOURS: Record<string, [number, number, number]> = {
  lean_to: [0.55, 0.45, 0.28],
  brick_hut: [0.72, 0.4, 0.28],
  store_pit: [0.45, 0.42, 0.38],
  field: [0.42, 0.52, 0.22],
  field_ripe: [0.62, 0.22, 0.38],
  pen: [0.5, 0.38, 0.22],
  workshop: [0.58, 0.48, 0.32],
  kiln: [0.62, 0.34, 0.24],
  records: [0.6, 0.5, 0.4],
  site: [0.6, 0.55, 0.45],
};

export const SPECIES_COLOURS: Record<Species, [number, number, number]> = {
  deer: [0.7, 0.5, 0.3],
  rabbit: [0.85, 0.82, 0.76],
  boar: [0.35, 0.25, 0.2],
  wolf: [0.45, 0.47, 0.5],
};

export const HUMAN_COLOUR: [number, number, number] = [0.93, 0.66, 0.42];
export const SETTLEMENT_COLOUR: [number, number, number] = [0.95, 0.8, 0.45];
export const SELECTION_COLOUR: [number, number, number] = [1, 0.85, 0.2];
