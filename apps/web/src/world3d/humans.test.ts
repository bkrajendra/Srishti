import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { NullEngine } from "@babylonjs/core/Engines/nullEngine";
import { Scene } from "@babylonjs/core/scene";
import { Matrix, Vector3 } from "@babylonjs/core/Maths/math.vector";
import { VertexBuffer } from "@babylonjs/core/Buffers/buffer";
import { LoadAssetContainerAsync } from "@babylonjs/core/Loading/sceneLoader";
import type { ActivityKind } from "../net/protocol";
import {
  ageScale,
  bakeClips,
  BAKED_CLIPS,
  chooseClip,
  loadHumanModel,
  vatLocal,
  vatOffsetFor,
  vatRow,
  type HumanLook,
  WEARY_RATE,
} from "./humans";

const glb = () => new Uint8Array(readFileSync(fileURLToPath(new URL("../../public/models/human.glb", import.meta.url))));
const look = (activity: ActivityKind | undefined, speed = 0, extra: Partial<HumanLook> = {}): HumanLook => ({
  activity,
  speed,
  injured: false,
  tired: false,
  id: 2,
  ...extra,
});

describe("chooseClip", () => {
  it("walks at a rate that matches ground speed", () => {
    expect(chooseClip(look("wander", 0.78))).toEqual({ clip: "walk", rate: 1 });
    expect(chooseClip(look("wander", 0.39)).rate).toBeCloseTo(0.5);
  });

  it("runs when fast, fleeing or hunting", () => {
    expect(chooseClip(look("wander", 2.4)).clip).toBe("run");
    expect(chooseClip(look("flee", 0.5)).clip).toBe("run");
    expect(chooseClip(look("hunt", 0.5)).clip).toBe("run");
  });

  it("does not flap between walk and run around the threshold", () => {
    expect(chooseClip(look("wander", 1.9)).clip).toBe("walk");
    expect(chooseClip(look("wander", 1.9, { current: "run" })).clip).toBe("run");
    expect(chooseClip(look("wander", 1.5, { current: "run" })).clip).toBe("walk");
  });

  it("limps when injured and carries when hauling", () => {
    expect(chooseClip(look("wander", 0.45, { injured: true }))).toEqual({ clip: "injured", rate: 1 });
    expect(chooseClip(look("store", 0.56))).toEqual({ clip: "walk_carry", rate: 1 });
  });

  it("maps every standing activity to a baked clip", () => {
    const kinds: ActivityKind[] = [
      "idle", "wander", "drink", "forage", "eat", "sleep", "flee", "socialise", "hunt", "feed", "court",
      "follow", "graze", "gather", "craft", "build", "store", "fetch", "tend", "harvest", "tame", "salvage",
    ];
    for (const k of kinds) expect(BAKED_CLIPS).toContain(chooseClip(look(k)).clip);
    expect(chooseClip(look("sleep")).clip).toBe("sleeping");
    expect(chooseClip(look("harvest")).clip).toBe("forage");
    expect(chooseClip(look(undefined)).clip).toBe("idle");
    expect(chooseClip(look("follow", 0, { tired: true }))).toEqual({ clip: "idle", rate: WEARY_RATE });
  });
});

describe("ageScale", () => {
  it("grows from about half size to adult at 16", () => {
    expect(ageScale(0)).toBeCloseTo(0.55);
    expect(ageScale(8)).toBeCloseTo(0.775);
    expect(ageScale(30)).toBe(1);
  });
});

describe("VAT phase", () => {
  const range = { start: 100, end: 132 };
  it("starts a clip on its first pose", () => {
    const t = 1234.567;
    const off = vatOffsetFor(range, 45, t, 0);
    expect(vatRow(range, 45, off, t)).toBe(101);
  });

  it("keeps the pose when the speed changes", () => {
    const t = 987.25;
    const off = vatOffsetFor(range, 30, t, 7.5);
    const local = vatLocal(range, 30, off, t);
    const off2 = vatOffsetFor(range, 55, t, local);
    expect(vatLocal(range, 55, off2, t)).toBeCloseTo(local, 6);
  });
});

describe("human model", () => {
  it("bakes poses that match Babylon's own skinning", async () => {
    const engine = new NullEngine();
    const scene = new Scene(engine);
    const container = await LoadAssetContainerAsync(glb(), scene, { pluginExtension: ".glb" });
    const { data, clips, mesh } = bakeClips(container, ["walk"]);
    const bones = mesh.skeleton!.bones.length;
    const rest = mesh.getVerticesData(VertexBuffer.PositionKind)!;
    const idx = mesh.getVerticesData(VertexBuffer.MatricesIndicesKind)!;
    const wts = mesh.getVerticesData(VertexBuffer.MatricesWeightsKind)!;

    // Reference: let Babylon pose the same frame and skin on the CPU.
    const walk = container.animationGroups.find((g) => g.name === "walk")!;
    const k = 12;
    walk.start(false, 1, walk.from, walk.to);
    walk.pause();
    walk.goToFrame(walk.from + k * 2);
    for (const b of mesh.skeleton!.bones) b.getTransformNode()?.computeWorldMatrix(true);
    mesh.computeWorldMatrix(true);
    mesh.skeleton!.prepare(true);
    const skinned = mesh.getPositionData(true, false)!;
    const world = mesh.getWorldMatrix();

    const row = clips.walk!.start + k;
    const m = new Matrix();
    let worst = 0;
    for (let v = 0; v < rest.length / 3; v += 97) {
      const p = new Vector3(rest[v * 3]!, rest[v * 3 + 1]!, rest[v * 3 + 2]!);
      const acc = Vector3.Zero();
      for (let j = 0; j < 4; j++) {
        const w = wts[v * 4 + j]!;
        if (!w) continue;
        Matrix.FromArrayToRef(data, (row * (bones + 1) + idx[v * 4 + j]!) * 16, m);
        acc.addInPlace(Vector3.TransformCoordinates(p, m).scale(w));
      }
      const ref = Vector3.TransformCoordinates(new Vector3(skinned[v * 3]!, skinned[v * 3 + 1]!, skinned[v * 3 + 2]!), world);
      worst = Math.max(worst, Vector3.Distance(acc, ref));
    }
    expect(worst).toBeLessThan(1e-4);
    engine.dispose();
  });

  it("loads as one mesh with every clip baked, standing on the ground facing +Z", async () => {
    const engine = new NullEngine();
    const scene = new Scene(engine);
    const model = await loadHumanModel(scene, glb());
    expect(scene.meshes).toEqual([model.mesh]);
    expect(Object.keys(model.clips)).toEqual([...BAKED_CLIPS]);
    const last = model.clips[BAKED_CLIPS[BAKED_CLIPS.length - 1]!];
    expect(model.manager.texture!.getSize().height).toBe(last.end + 1);
    // Rows stay under the 4096 texture limit common on older GPUs.
    expect(last.end + 1).toBeLessThan(4096);

    // Idle frame 0: feet near y = 0, head near 1.75 m, toes ahead of heels on +Z.
    const bones = model.mesh.skeleton!.bones.length;
    const names = model.mesh.skeleton!.bones.map((b) => b.name);
    const vat = (bakeRow: number, bone: string) => {
      const m = Matrix.FromArray(model.vat, (bakeRow * (bones + 1) + names.indexOf(bone)) * 16);
      return Vector3.TransformCoordinates(model.mesh.skeleton!.bones[names.indexOf(bone)]!.getAbsoluteInverseBindMatrix().invert().getTranslation(), m);
    };
    const row = model.clips.idle.start;
    const head = vat(row, "Head");
    const toe = vat(row, "Toe.L");
    const foot = vat(row, "Foot.L");
    expect(head.y).toBeGreaterThan(1.4);
    expect(toe.y).toBeLessThan(0.1);
    expect(toe.z).toBeGreaterThan(foot.z);
    engine.dispose();
  });
});
