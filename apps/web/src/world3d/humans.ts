// Human figures: one skinned glTF model, its clips baked into a vertex animation texture (VAT)
// so every person is a thin instance of one mesh with its own clip, phase, size and tint.
// The whole population draws in one call; nothing is skinned on the CPU per person.
import "@babylonjs/loaders/glTF/glTFFileLoader";
import "@babylonjs/loaders/glTF/2.0/glTFLoader";
import { BakedVertexAnimationManager } from "@babylonjs/core/BakedVertexAnimation/bakedVertexAnimationManager";
import { StandardMaterial } from "@babylonjs/core/Materials/standardMaterial";
import { RawTexture } from "@babylonjs/core/Materials/Textures/rawTexture";
import { Texture } from "@babylonjs/core/Materials/Textures/texture";
import { Color3 } from "@babylonjs/core/Maths/math.color";
import { Matrix } from "@babylonjs/core/Maths/math.vector";
import { LoadAssetContainerAsync } from "@babylonjs/core/Loading/sceneLoader";
import type { AnimationGroup } from "@babylonjs/core/Animations/animationGroup";
import type { AssetContainer } from "@babylonjs/core/assetContainer";
import { Mesh } from "@babylonjs/core/Meshes/mesh";
import { VertexBuffer } from "@babylonjs/core/Buffers/buffer";
import type { Scene } from "@babylonjs/core/scene";
import type { ActivityKind } from "../net/protocol";

/** Where the viewer fetches the model from (apps/web/public/models). */
export const HUMAN_MODEL_URL = "/models/human.glb";

/**
 * World units per metre for an adult. A tile is one unit and 10 m, so true scale would make a
 * person 0.17 units tall; figures are exaggerated about 5x to stay readable, like the old capsule.
 */
export const HUMAN_SCALE = 0.52;

/** Clips baked into the texture. All loop; one-shot transitions in the asset are not used yet. */
export const BAKED_CLIPS = [
  "idle", "walk", "run", "walk_carry", "injured", "talk", "listen", "talk_expressive", "comfort",
  "seated_idle", "craft", "sleeping", "mourn", "forage", "gather", "eat", "drink", "chop", "build",
  "hunt_ready", "curious", "frightened", "tired", "think",
] as const;
export type ClipName = (typeof BAKED_CLIPS)[number];

/** Ground speed (m/s) at which each locomotion clip's feet do not slide, from the asset catalogue. */
const NATIVE_SPEED: Partial<Record<ClipName, number>> = { walk: 0.78, run: 2.4, walk_carry: 0.56, injured: 0.45 };

/** Source clips are keyed at 30 fps; Babylon counts glTF time in 60 fps frames. */
const BAKE_FPS = 30;
const GLTF_FPS = 60;

export interface ClipRange {
  /** First and last texture row. The last row repeats the first pose, so loops are seamless. */
  start: number;
  end: number;
}

export interface ClipChoice {
  clip: ClipName;
  /** Playback speed relative to the authored speed. */
  rate: number;
}

export interface HumanLook {
  /** Activity from the latest frame or snapshot; undefined before the first one. */
  activity?: ActivityKind;
  /** Ground speed of the figure as drawn, in model metres per second. */
  speed: number;
  /** Health below which a moving person limps. */
  injured: boolean;
  /** Very tired people slump when idle. */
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
    case "store":
    case "fetch":
      return still("gather");
    case "craft":
      return still("craft");
    case "build":
      return either("build", "chop");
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
      if (look.tired) return still("tired");
      if (look.injured) return still("mourn");
      return still("idle");
  }
}

/**
 * Body scale for an age in years: about 0.55 of adult height at birth, full height at 16.
 * Children are drawn as smaller adults until child and infant bodies exist.
 */
export function ageScale(years: number): number {
  return 0.55 + 0.45 * clamp(years / 16, 0, 1);
}

/**
 * VAT shader phase: given the instance settings (start, end, offset, fps) the shader shows row
 * `start + 1 + floor(mod(fract(t * fps / total) * n + offset, n))`, with total = end - start + 1
 * and n = total - 1 once t * fps >= total. These helpers pick offsets so a clip starts at its
 * first pose, and so a speed change does not jump to another pose.
 */
export function vatRow(range: ClipRange, fps: number, offset: number, time: number): number {
  const total = range.end - range.start + 1;
  const n = total - 1;
  const t = (time * fps) / total;
  const f = (t - Math.floor(t)) * n;
  return range.start + 1 + Math.floor((((f + offset) % n) + n) % n);
}

/** Offset that makes `vatRow` show local frame `local` (0..n) at `time`. */
export function vatOffsetFor(range: ClipRange, fps: number, time: number, local: number): number {
  const total = range.end - range.start + 1;
  const n = total - 1;
  const t = (time * fps) / total;
  const f = (t - Math.floor(t)) * n;
  return (((local - f) % n) + n) % n;
}

/** Local frame (0..n, fractional) that `offset` shows at `time`. */
export function vatLocal(range: ClipRange, fps: number, offset: number, time: number): number {
  const total = range.end - range.start + 1;
  const n = total - 1;
  const t = (time * fps) / total;
  const f = (t - Math.floor(t)) * n;
  return (((f + offset) % n) + n) % n;
}

export interface HumanModel {
  mesh: Mesh;
  clips: Record<ClipName, ClipRange>;
  manager: BakedVertexAnimationManager;
  /** Authored frames per second; multiply by the clip rate for the instance's fps. */
  fps: number;
  /** The baked matrices behind the texture, (bones + 1) per row. */
  vat: Float32Array;
}

/**
 * Bake the chosen clips into bone matrices, one row of (bones + 1) matrices per frame.
 * Each matrix maps a rest-pose vertex in mesh space to its posed position in world space, so
 * the glTF loader's right-to-left-handed root conversion is folded in and the mesh itself can
 * sit at the origin with no parent. Exported for tests.
 */
export function bakeClips(container: AssetContainer, names: readonly string[]): { data: Float32Array; clips: Record<string, ClipRange>; mesh: Mesh } {
  const skeleton = container.skeletons[0];
  const mesh = container.meshes.find((m): m is Mesh => m instanceof Mesh && m.skeleton === skeleton && m.getTotalVertices() > 0);
  if (!skeleton || !mesh) throw new Error("human model: no skinned mesh");
  const groups = new Map<string, AnimationGroup>(container.animationGroups.map((g) => [g.name, g]));
  for (const g of container.animationGroups) g.stop();

  const bones = skeleton.bones.length;
  const floatsPerFrame = (bones + 1) * 16;
  const plan = names.map((name) => {
    const g = groups.get(name);
    if (!g) throw new Error(`human model: clip "${name}" missing`);
    const frames = Math.round(((g.to - g.from) / GLTF_FPS) * BAKE_FPS) + 1;
    return { name, g, frames };
  });
  const totalFrames = plan.reduce((s, p) => s + p.frames, 0);
  const data = new Float32Array(floatsPerFrame * totalFrames);
  const clips: Record<string, ClipRange> = {};
  const world = Matrix.Identity();
  const posed = new Matrix();
  let row = 0;
  for (const { name, g, frames } of plan) {
    clips[name] = { start: row, end: row + frames - 1 };
    g.start(false, 1, g.from, g.to);
    g.pause();
    for (let k = 0; k < frames; k++) {
      g.goToFrame(Math.min(g.to, g.from + (k * GLTF_FPS) / BAKE_FPS));
      // Bones follow linked transform nodes; refresh the hierarchy, then the skin matrices.
      for (const b of skeleton.bones) b.getTransformNode()?.computeWorldMatrix(true);
      mesh.computeWorldMatrix(true);
      skeleton.prepare(true);
      const m = skeleton.getTransformMatrices(mesh);
      // Skin matrices are in mesh space; append the mesh's world transform (root conversion).
      world.copyFrom(mesh.getWorldMatrix());
      const base = row * floatsPerFrame;
      for (let b = 0; b < bones; b++) {
        Matrix.FromArrayToRef(m, b * 16, posed);
        posed.multiplyToRef(world, posed);
        posed.copyToArray(data, base + b * 16);
      }
      row++;
    }
    g.stop();
  }
  return { data, clips, mesh };
}

/** Load the model into `scene` and set it up for VAT thin instances. */
export async function loadHumanModel(scene: Scene, source: string | Uint8Array = HUMAN_MODEL_URL): Promise<HumanModel> {
  const container = await LoadAssetContainerAsync(source, scene, { pluginExtension: ".glb" });
  const { data, clips, mesh } = bakeClips(container, BAKED_CLIPS);

  // The baked matrices include the root's mirror (determinant -1), which reverses triangle
  // winding; flip the indices back so front faces stay front faces.
  const indices = mesh.getIndices();
  if (indices) {
    const flipped = Array.from(indices);
    for (let i = 0; i < flipped.length; i += 3) [flipped[i + 1], flipped[i + 2]] = [flipped[i + 2]!, flipped[i + 1]!];
    mesh.setIndices(flipped);
  }
  // glTF vertex colours are linear; the scene's StandardMaterials work in gamma space.
  const colours = mesh.getVerticesData(VertexBuffer.ColorKind);
  if (colours) {
    const g = new Float32Array(colours.length);
    for (let i = 0; i < colours.length; i++) g[i] = i % 4 === 3 ? colours[i]! : Math.pow(colours[i]!, 1 / 2.2);
    mesh.setVerticesData(VertexBuffer.ColorKind, g, false, 4);
  }

  container.addAllToScene();
  for (const g of container.animationGroups) g.dispose();
  // Keep only the skinned mesh, at the origin: instance matrices place each person.
  // Bones no longer follow the glTF nodes: the texture holds every pose.
  for (const b of mesh.skeleton!.bones) b.linkTransformNode(null);
  mesh.parent = null;
  mesh.position.setAll(0);
  mesh.rotationQuaternion = null;
  mesh.rotation.setAll(0);
  mesh.scaling.setAll(1);
  for (const m of container.meshes) if (m !== mesh) m.dispose(false, true);
  for (const t of container.transformNodes) if (!t.isDisposed()) t.dispose(false, true);

  const mat = new StandardMaterial("human", scene);
  mat.diffuseColor = new Color3(1, 1, 1);
  mat.specularColor = new Color3(0.04, 0.04, 0.04);
  // Clothing is single-layer shells, open at the hems.
  mat.backFaceCulling = false;
  mat.twoSidedLighting = true;
  mesh.material = mat;
  mesh.useVertexColors = true;
  mesh.hasVertexAlpha = false;

  const bones = mesh.skeleton!.bones.length;
  const rows = data.length / ((bones + 1) * 16);
  const texture = RawTexture.CreateRGBATexture(data, (bones + 1) * 4, rows, scene, false, false, Texture.NEAREST_NEAREST, 1);
  texture.name = "human-vat";
  const manager = new BakedVertexAnimationManager(scene);
  manager.texture = texture;
  mesh.bakedVertexAnimationManager = manager;
  return { mesh, clips: clips as Record<ClipName, ClipRange>, manager, fps: BAKE_FPS, vat: data };
}
