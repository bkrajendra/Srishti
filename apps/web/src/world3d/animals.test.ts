import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { NullEngine } from "@babylonjs/core/Engines/nullEngine";
import { Scene } from "@babylonjs/core/scene";
import { Matrix, Vector3 } from "@babylonjs/core/Maths/math.vector";
import type { Species } from "../net/protocol";
import { ANIMAL_CLIPS, ANIMALS, animalAgeScale, chooseAnimalClip, loadAnimalModel } from "./animals";

const glb = (s: Species) => new Uint8Array(readFileSync(fileURLToPath(new URL(`../../public/models/${s}.glb`, import.meta.url))));

describe("chooseAnimalClip", () => {
  const deer = ANIMALS.deer;
  it("walks, runs and settles", () => {
    expect(chooseAnimalClip(deer, { activity: "wander", speed: deer.walk })).toEqual({ clip: "walk", rate: 1 });
    expect(chooseAnimalClip(deer, { activity: "flee", speed: 0.5 }).clip).toBe("run");
    expect(chooseAnimalClip(deer, { activity: "wander", speed: deer.walk * 3 }).clip).toBe("run");
    expect(chooseAnimalClip(deer, { activity: "wander", speed: deer.walk * 2.1, current: "run" }).clip).toBe("run");
    expect(chooseAnimalClip(deer, { activity: "graze", speed: 0 }).clip).toBe("graze");
    expect(chooseAnimalClip(deer, { activity: "drink", speed: 0 }).clip).toBe("graze");
    expect(chooseAnimalClip(deer, { activity: "sleep", speed: 0 }).clip).toBe("sleep");
    expect(chooseAnimalClip(deer, { activity: "follow", speed: 0 }).clip).toBe("idle");
  });

  it("grows young animals to full size", () => {
    expect(animalAgeScale(deer, 0)).toBeCloseTo(0.5);
    expect(animalAgeScale(deer, 10)).toBe(1);
  });
});

describe.each(Object.keys(ANIMALS) as Species[])("%s model", (species) => {
  it("loads as one mesh with every clip, on the ground, facing +Z, lying low asleep", async () => {
    const engine = new NullEngine();
    const scene = new Scene(engine);
    const model = await loadAnimalModel(scene, species, glb(species));
    expect(scene.meshes).toEqual([model.mesh]);
    expect(Object.keys(model.clips)).toEqual([...ANIMAL_CLIPS]);
    expect(model.mesh.getTotalIndices() / 3).toBeLessThan(5000);
    const skeleton = model.mesh.skeleton!;
    expect(skeleton.bones.length).toBeLessThanOrEqual(30);
    const names = skeleton.bones.map((b) => b.name);
    const joint = (row: number, bone: string) => {
      const b = skeleton.bones[names.indexOf(bone)]!;
      const m = Matrix.FromArray(model.vat, (row * (skeleton.bones.length + 1) + names.indexOf(bone)) * 16);
      const restHead = b.getAbsoluteInverseBindMatrix().clone().invert().getTranslation();
      return Vector3.TransformCoordinates(restHead, m);
    };
    const idle = model.clips.idle.start;
    const head = joint(idle, "Head");
    const pelvis = joint(idle, "Pelvis");
    expect(head.z).toBeGreaterThan(pelvis.z);
    for (const foot of ["HindFoot.L", "FrontFoot.R"]) expect(joint(idle, foot).y).toBeLessThan(pelvis.y * 0.5);
    const asleep = joint(model.clips.sleep.start + 10, "Pelvis");
    expect(asleep.y).toBeLessThan(pelvis.y * 0.6);
    engine.dispose();
  });
});
