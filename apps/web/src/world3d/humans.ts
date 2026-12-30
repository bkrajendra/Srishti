// The human figure: which baked clip shows what a person is doing, and how big they are.
import { appUrl } from "../net/base";
import type { ActivityKind } from "../net/protocol";
import { loadVatModel, type ClipChoice as Choice, type VatModel } from "./vat";
import type { Scene } from "@babylonjs/core/scene";

export { bakeClips, vatLocal, vatOffsetFor, vatRow, type ClipRange } from "./vat";

/** Where the viewer fetches the model from (apps/web/public/models). */
export const HUMAN_MODEL_URL = appUrl("models/human.glb");

/**
 * World units per metre for an adult. A tile is one unit and 10 m, so true scale would make a
 * person 0.17 units tall; figures are exaggerated about 5x to stay readable, like the old capsule.
 */
export const HUMAN_SCALE = 0.52;

/** Clips baked into the texture. All loop; one-shot transitions in the asset are not used yet. */
export const BAKED_CLIPS = [
  "idle", "walk", "run", "walk_carry", "injured", "talk", "listen", "talk_expressive", "comfort",
  "seated_idle", "craft", "sleeping", "mourn", "forage", "gather", "eat", "drink", "chop", "build",
  "hunt_ready", "curious", "frightened", "think",
] as const;
export type ClipName = (typeof BAKED_CLIPS)[number];

/** Ground speed (m/s) at which each locomotion clip's feet do not slide, from the asset catalogue. */
const NATIVE_SPEED: Partial<Record<ClipName, number>> = { walk: 0.78, run: 2.4, walk_carry: 0.56, injured: 0.45 };

/** How slowly those who are very tired stand about. */
export const WEARY_RATE = 0.6;

export type ClipChoice = Choice<ClipName>;

export interface HumanLook {
  /** Activity from the latest frame or snapshot; undefined before the first one. */
  activity?: ActivityKind;
  /** Ground speed of the figure as drawn, in model metres per second. */
  speed: number;
  /** Health below which a moving person limps. */
  injured: boolean;
  /** Very tired people stand about more slowly. */
  tired: boolean;
  /** Stable per person, to vary which of two equivalent clips plays. */
  id: number;
  /** The clip playing now, so walk and run do not flap around the threshold. */
  current?: ClipName | null;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Fastest walk cadence relative to the authored clip before switching to a run. */
const WALK_MAX_RATE = 2.6;
/** A runner keeps running until below this cadence of the walk, so speed noise does not flap. */
const RUN_TO_WALK_RATE = 2.1;

/** Speeds below this (model m/s) count as standing still. */
export const MOVING_SPEED = 0.08;

/** Which clip shows what someone is doing. Pure, so it is unit tested. */
export function chooseClip(look: HumanLook): ClipChoice {
  const a = look.activity ?? "idle";
  if (look.speed > MOVING_SPEED) {
    const run = (s: number): ClipChoice => ({ clip: "run", rate: clamp(s / NATIVE_SPEED.run!, 0.7, 2.5) });
    if (a === "flee" || a === "hunt") return run(Math.max(look.speed, 1.6));
    if (look.injured) return { clip: "injured", rate: clamp(look.speed / NATIVE_SPEED.injured!, 0.6, 2) };
    if (a === "store" || a === "fetch") return { clip: "walk_carry", rate: clamp(look.speed / NATIVE_SPEED.walk_carry!, 0.6, 2.2) };
    // At 1x people cover about 1.9 model m/s, a brisk walk at 2.5x the authored cadence.
    // Faster than that a walk looks frantic, so people run instead.
    const runFrom = look.current === "run" ? RUN_TO_WALK_RATE : WALK_MAX_RATE;
    if (look.speed > NATIVE_SPEED.walk! * runFrom) return run(look.speed);
    return { clip: "walk", rate: clamp(look.speed / NATIVE_SPEED.walk!, 0.5, WALK_MAX_RATE) };
  }
  const still = (clip: ClipName): ClipChoice => ({ clip, rate: 1 });
  const either = (x: ClipName, y: ClipName) => still(look.id % 2 === 0 ? x : y);
  switch (a) {
    case "sleep":
      return still("sleeping");
    case "eat":
      return still("eat");
    case "drink":
      return still("drink");
    case "forage":
    case "harvest":
    case "tend":
      return still("forage");
    case "gather":
    case "salvage":
    case "store":
    case "fetch":
      return still("gather");
    case "craft":
    case "experiment":
    case "record":
      return still("craft");
    case "build":
      return either("build", "chop");
    case "study":
      return still("seated_idle");
    case "socialise":
      return either("talk", "listen");
    case "court":
      return still("talk_expressive");
    case "feed":
    case "tame":
      return still("comfort");
    case "hunt":
      return still("hunt_ready");
    case "flee":
      return still("frightened");
    case "wander":
      return still("curious");
    case "follow":
    case "graze":
    case "idle":
    default:
      if (look.injured) return still("mourn");
      // The model's "tired" clip has a hand at the neck, which bends the arm out of shape.
      return { clip: "idle", rate: look.tired ? WEARY_RATE : 1 };
  }
}

/**
 * Body scale for an age in years: about 0.55 of adult height at birth, full height at 16.
 * Children are drawn as smaller adults until child and infant bodies exist.
 */
export function ageScale(years: number): number {
  return 0.55 + 0.45 * clamp(years / 16, 0, 1);
}

export type HumanModel = VatModel<ClipName>;

/** Load the human model into `scene`. */
export function loadHumanModel(scene: Scene, source: string | Uint8Array = HUMAN_MODEL_URL): Promise<HumanModel> {
  return loadVatModel(scene, source, BAKED_CLIPS, "human");
}
