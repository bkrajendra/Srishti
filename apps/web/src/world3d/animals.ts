// Animal figures: rigged low-poly models built in Blender (see assets/blender/animals), one
// per species, drawn like people as VAT thin instances.
import { appUrl } from "../net/base";
import type { Scene } from "@babylonjs/core/scene";
import type { ActivityKind, Species } from "../net/protocol";
import { loadVatModel, type ClipChoice, type VatModel } from "./vat";

export const ANIMAL_CLIPS = ["idle", "walk", "run", "graze", "sleep"] as const;
export type AnimalClip = (typeof ANIMAL_CLIPS)[number];
export type AnimalModel = VatModel<AnimalClip>;

export interface AnimalSpec {
  url: string;
  /** World units per metre: people use 0.52; rabbits are exaggerated further to stay visible. */
  unitsPerMetre: number;
  /** Ground speed (m/s) at which the walk and run clips' feet do not slide, from the rig's stride. */
  walk: number;
  run: number;
  /** Age (years) at which a young animal reaches full size. */
  adultYears: number;
}

export const ANIMALS: Record<Species, AnimalSpec> = {
  deer: { url: appUrl("models/deer.glb"), unitsPerMetre: 0.52, walk: 0.98, run: 3.6, adultYears: 1.5 },
  boar: { url: appUrl("models/boar.glb"), unitsPerMetre: 0.52, walk: 0.85, run: 3.2, adultYears: 1.5 },
  wolf: { url: appUrl("models/wolf.glb"), unitsPerMetre: 0.52, walk: 0.99, run: 3.3, adultYears: 1 },
  rabbit: { url: appUrl("models/rabbit.glb"), unitsPerMetre: 0.8, walk: 0.47, run: 1.5, adultYears: 0.3 },
};

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Cadence limits: a walk faster than this becomes a run; a run slower than RUN_TO_WALK becomes a walk. */
const WALK_MAX_RATE = 2.4;
const RUN_TO_WALK_RATE = 1.9;
const MOVING_SPEED = 0.05;

export interface AnimalLook {
  activity?: ActivityKind;
  /** Ground speed as drawn, in model metres per second. */
  speed: number;
  current?: AnimalClip | null;
}

/** Which clip shows what an animal is doing. Pure, so it is unit tested. */
export function chooseAnimalClip(spec: AnimalSpec, look: AnimalLook): ClipChoice<AnimalClip> {
  const a = look.activity ?? "idle";
  if (look.speed > MOVING_SPEED) {
    const runFrom = look.current === "run" ? RUN_TO_WALK_RATE : WALK_MAX_RATE;
    if (a === "flee" || a === "hunt" || look.speed > spec.walk * runFrom) {
      return { clip: "run", rate: clamp(Math.max(look.speed, spec.run * 0.6) / spec.run, 0.6, 2.5) };
    }
    return { clip: "walk", rate: clamp(look.speed / spec.walk, 0.5, WALK_MAX_RATE) };
  }
  switch (a) {
    case "sleep":
      return { clip: "sleep", rate: 1 };
    case "graze":
    case "eat":
    case "drink":
    case "forage":
    case "feed":
      return { clip: "graze", rate: 1 };
    default:
      return { clip: "idle", rate: 1 };
  }
}

/** Young animals grow from half size to full size. */
export function animalAgeScale(spec: AnimalSpec, years: number): number {
  return 0.5 + 0.5 * clamp(years / spec.adultYears, 0, 1);
}

export function loadAnimalModel(scene: Scene, species: Species, source?: string | Uint8Array): Promise<AnimalModel> {
  return loadVatModel(scene, source ?? ANIMALS[species].url, ANIMAL_CLIPS, species);
}
