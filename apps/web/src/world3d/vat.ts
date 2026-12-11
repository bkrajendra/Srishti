// Vertex animation textures (VAT): a skinned glTF model's clips baked into bone matrices so
// every figure of a kind is a thin instance of one mesh with its own clip, phase, size and
// tint. The whole kind draws in one call; nothing is skinned on the CPU per figure.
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

/** Source clips are keyed at 30 fps; Babylon counts glTF time in 60 fps frames. */
export const BAKE_FPS = 30;
const GLTF_FPS = 60;

export interface ClipRange {
  /** First and last texture row. The last row repeats the first pose, so loops are seamless. */
  start: number;
  end: number;
}

export interface ClipChoice<C extends string = string> {
  clip: C;
  /** Playback speed relative to the authored speed. */
  rate: number;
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

export interface VatModel<C extends string = string> {
  mesh: Mesh;
  clips: Record<C, ClipRange>;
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
  if (!skeleton || !mesh) throw new Error("model: no skinned mesh");
  const groups = new Map<string, AnimationGroup>(container.animationGroups.map((g) => [g.name, g]));
  for (const g of container.animationGroups) g.stop();

  const bones = skeleton.bones.length;
  const floatsPerFrame = (bones + 1) * 16;
  const plan = names.map((name) => {
    const g = groups.get(name);
    if (!g) throw new Error(`model: clip "${name}" missing`);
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

/** Load a model into `scene`, bake `names`, and set it up for VAT thin instances. */
export async function loadVatModel<C extends string>(
  scene: Scene,
  source: string | Uint8Array,
  names: readonly C[],
  name: string,
): Promise<VatModel<C>> {
  const container = await LoadAssetContainerAsync(source, scene, { pluginExtension: ".glb" });
  const { data, clips, mesh } = bakeClips(container, names);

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
  mesh.name = name;
  mesh.position.setAll(0);
  mesh.rotationQuaternion = null;
  mesh.rotation.setAll(0);
  mesh.scaling.setAll(1);
  for (const m of container.meshes) if (m !== mesh) m.dispose(false, true);
  for (const t of container.transformNodes) if (!t.isDisposed()) t.dispose(false, true);

  const mat = new StandardMaterial(name, scene);
  mat.diffuseColor = new Color3(1, 1, 1);
  mat.specularColor = new Color3(0.04, 0.04, 0.04);
  // Clothing and ears are single-layer shells.
  mat.backFaceCulling = false;
  mat.twoSidedLighting = true;
  mesh.material = mat;
  mesh.useVertexColors = true;
  mesh.hasVertexAlpha = false;

  const bones = mesh.skeleton!.bones.length;
  const rows = data.length / ((bones + 1) * 16);
  const texture = RawTexture.CreateRGBATexture(data, (bones + 1) * 4, rows, scene, false, false, Texture.NEAREST_NEAREST, 1);
  texture.name = `${name}-vat`;
  const manager = new BakedVertexAnimationManager(scene);
  manager.texture = texture;
  mesh.bakedVertexAnimationManager = manager;
  return { mesh, clips: clips as Record<C, ClipRange>, manager, fps: BAKE_FPS, vat: data };
}
