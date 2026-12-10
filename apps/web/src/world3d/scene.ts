// Deep imports keep the bundle to what is used (the root barrel pulls in all of Babylon).
import "@babylonjs/core/Meshes/thinInstanceMesh";
import "@babylonjs/core/Culling/ray";
import { ArcRotateCamera } from "@babylonjs/core/Cameras/arcRotateCamera";
import { Engine } from "@babylonjs/core/Engines/engine";
import { PointerEventTypes } from "@babylonjs/core/Events/pointerEvents";
import { DirectionalLight } from "@babylonjs/core/Lights/directionalLight";
import { HemisphericLight } from "@babylonjs/core/Lights/hemisphericLight";
import { StandardMaterial } from "@babylonjs/core/Materials/standardMaterial";
import { Color3, Color4 } from "@babylonjs/core/Maths/math.color";
import { Matrix, Quaternion, Vector3 } from "@babylonjs/core/Maths/math.vector";
import { CreateBox } from "@babylonjs/core/Meshes/Builders/boxBuilder";
import { CreateCapsule } from "@babylonjs/core/Meshes/Builders/capsuleBuilder";
import { CreateCylinder } from "@babylonjs/core/Meshes/Builders/cylinderBuilder";
import { CreateDisc } from "@babylonjs/core/Meshes/Builders/discBuilder";
import { CreatePolyhedron } from "@babylonjs/core/Meshes/Builders/polyhedronBuilder";
import { CreateSphere } from "@babylonjs/core/Meshes/Builders/sphereBuilder";
import { CreateTorus } from "@babylonjs/core/Meshes/Builders/torusBuilder";
import { CreateTube } from "@babylonjs/core/Meshes/Builders/tubeBuilder";
import { Mesh } from "@babylonjs/core/Meshes/mesh";
import { VertexData } from "@babylonjs/core/Meshes/mesh.vertexData";
import { Scene } from "@babylonjs/core/scene";
import type { EntityId, EntityRecord, MoverDto, ServerMessage, TerrainGrid, WorldStatus } from "../net/protocol";
import { HUMAN_COLOUR, RESOURCE_COLOURS, SELECTION_COLOUR, SETTLEMENT_COLOUR, SPECIES_COLOURS, STRUCTURE_COLOURS, TERRAIN_COLOURS } from "./palette";
import { FrameClock, MAX_SLIDE_TILES } from "./interp";
import { HeightField, tint } from "./terrain";

type Rgb = [number, number, number];

/** One base mesh drawn as many thin instances (one draw call per kind). */
class InstanceGroup {
  ids: EntityId[] = [];
  index = new Map<EntityId, number>();
  matrices = new Float32Array(0);

  constructor(readonly mesh: Mesh) {
    mesh.thinInstanceEnablePicking = true;
    mesh.isPickable = true;
    mesh.alwaysSelectAsActiveMesh = true;
  }

  reset(ids: EntityId[]): void {
    this.ids = ids;
    this.index = new Map(ids.map((id, i) => [id, i]));
    this.matrices = new Float32Array(ids.length * 16);
    this.mesh.thinInstanceSetBuffer("matrix", this.matrices, 16, false);
    this.mesh.setEnabled(ids.length > 0);
  }

  set(i: number, m: Matrix): void {
    m.copyToArray(this.matrices, i * 16);
  }

  flush(): void {
    if (this.ids.length) this.mesh.thinInstanceBufferUpdated("matrix");
  }
}

interface MoverState {
  group: InstanceGroup;
  slot: number;
  from: Vector3;
  to: Vector3;
  yaw: number;
  scale: number;
}

interface ResourceState {
  group: InstanceGroup;
  slot: number;
  pos: Vector3;
  capacity: number;
  quantity: number;
  baseScale: number;
}

/**
 * Babylon.js view of the authoritative world. It only renders what the host sends: it holds
 * no rules, never advances time and never decides outcomes. Frames are absolute, so dropped
 * frames simply mean a longer interpolation.
 */
export class WorldScene {
  private readonly engine: Engine;
  private readonly scene: Scene;
  private readonly camera: ArcRotateCamera;
  private readonly hemi: HemisphericLight;
  private readonly sun: DirectionalLight;
  private terrainMesh: Mesh | null = null;
  private heights: HeightField | null = null;
  private readonly groups = new Map<string, InstanceGroup>();
  private readonly movers = new Map<EntityId, MoverState>();
  private readonly resources = new Map<EntityId, ResourceState>();
  /** Buildings and sites: positions only, they never move. */
  private readonly statics = new Map<EntityId, Vector3>();
  private readonly ring: Mesh;
  private readonly clock = new FrameClock(250);
  /** Tick of the last frame whose positions were applied. */
  private lastTick = -1;
  private selected: EntityId | null = null;
  private follow = false;
  private daylight = 1;
  private targetDaylight = 1;
  private readonly tmp = new Matrix();
  private readonly resizeObserver: ResizeObserver;

  constructor(
    canvas: HTMLCanvasElement,
    private readonly onPick: (id: EntityId | null) => void,
  ) {
    // WebGL 2 baseline. WebGPU can be added later behind feature detection.
    this.engine = new Engine(canvas, true, { preserveDrawingBuffer: false, stencil: false, antialias: true }, true);
    this.scene = new Scene(this.engine);
    this.scene.clearColor = new Color4(0.55, 0.7, 0.85, 1);
    this.scene.skipPointerMovePicking = true;

    this.camera = new ArcRotateCamera("camera", -Math.PI / 2, 0.9, 60, Vector3.Zero(), this.scene);
    this.camera.lowerBetaLimit = 0.2;
    this.camera.upperBetaLimit = 1.35;
    this.camera.lowerRadiusLimit = 6;
    this.camera.upperRadiusLimit = 220;
    this.camera.wheelDeltaPercentage = 0.02;
    this.camera.panningSensibility = 60;
    this.camera.attachControl(canvas, true);

    this.hemi = new HemisphericLight("sky", new Vector3(0.2, 1, 0.1), this.scene);
    this.hemi.groundColor = new Color3(0.25, 0.22, 0.2);
    this.sun = new DirectionalLight("sun", new Vector3(-0.5, -1, -0.3), this.scene);

    this.ring = CreateTorus("selection", { diameter: 1.4, thickness: 0.12, tessellation: 32 }, this.scene);
    this.ring.material = this.material("selection", SELECTION_COLOUR, 0.6);
    this.ring.isPickable = false;
    this.ring.setEnabled(false);

    this.createGroups();

    this.scene.onPointerObservable.add((info) => {
      if (info.type !== PointerEventTypes.POINTERTAP) return;
      // Picking first tests each group's overall bounding box, which Babylon does not update
      // when thin instance matrices change. Refresh it, or clicks away from the origin miss.
      for (const g of this.groups.values()) if (g.ids.length) g.mesh.thinInstanceRefreshBoundingInfo(false);
      const pick = this.scene.pick(this.scene.pointerX, this.scene.pointerY, (m) => m.isPickable && m !== this.terrainMesh);
      const group = pick?.pickedMesh ? [...this.groups.values()].find((g) => g.mesh === pick.pickedMesh) : undefined;
      const id = group && pick.thinInstanceIndex >= 0 ? group.ids[pick.thinInstanceIndex] : undefined;
      this.onPick(id ?? null);
    });

    this.scene.onBeforeRenderObservable.add(() => this.animate());
    this.engine.runRenderLoop(() => this.scene.render());
    this.resizeObserver = new ResizeObserver(() => this.engine.resize());
    this.resizeObserver.observe(canvas);
  }

  dispose(): void {
    this.resizeObserver.disconnect();
    this.engine.stopRenderLoop();
    this.scene.dispose();
    this.engine.dispose();
  }

  private material(name: string, rgb: Rgb, emissive = 0): StandardMaterial {
    const m = new StandardMaterial(name, this.scene);
    m.diffuseColor = new Color3(...rgb);
    m.specularColor = new Color3(0.05, 0.05, 0.05);
    if (emissive) m.emissiveColor = new Color3(rgb[0] * emissive, rgb[1] * emissive, rgb[2] * emissive);
    return m;
  }

  private createGroups(): void {
    const s = this.scene;
    const add = (key: string, mesh: Mesh, rgb: Rgb) => {
      mesh.material = this.material(key, rgb);
      this.groups.set(key, new InstanceGroup(mesh));
    };
    // Proportions are exaggerated so a 10 m tile still shows readable figures.
    const human = CreateCapsule("human", { height: 0.9, radius: 0.18, tessellation: 8, subdivisions: 1 }, s);
    human.bakeTransformIntoVertices(Matrix.Translation(0, 0.45, 0));
    add("human", human, HUMAN_COLOUR);
    const animal = (key: "deer" | "rabbit" | "boar" | "wolf", w: number, h: number, d: number) => {
      const m = CreateBox(key, { width: w, height: h, depth: d }, s);
      m.bakeTransformIntoVertices(Matrix.Translation(0, h / 2, 0));
      add(key, m, SPECIES_COLOURS[key]);
    };
    animal("deer", 0.25, 0.45, 0.7);
    animal("rabbit", 0.18, 0.18, 0.28);
    animal("boar", 0.28, 0.32, 0.55);
    animal("wolf", 0.24, 0.36, 0.65);

    const tree = CreateCylinder("wood", { diameterTop: 0, diameterBottom: 0.9, height: 1.8, tessellation: 7 }, s);
    tree.bakeTransformIntoVertices(Matrix.Translation(0, 0.9, 0));
    add("wood", tree, RESOURCE_COLOURS.wood);
    const bush = CreateSphere("berries", { diameter: 0.6, segments: 4 }, s);
    bush.bakeTransformIntoVertices(Matrix.Translation(0, 0.25, 0));
    add("berries", bush, RESOURCE_COLOURS.berries);
    const fibre = CreateCylinder("fibre", { diameter: 0.25, height: 0.6, tessellation: 5 }, s);
    fibre.bakeTransformIntoVertices(Matrix.Translation(0, 0.3, 0));
    add("fibre", fibre, RESOURCE_COLOURS.fibre);
    const stone = CreatePolyhedron("stone", { type: 1, size: 0.3 }, s);
    stone.bakeTransformIntoVertices(Matrix.Translation(0, 0.15, 0));
    add("stone", stone, RESOURCE_COLOURS.stone);
    const clay = CreateCylinder("clay", { diameter: 0.7, height: 0.12, tessellation: 8 }, s);
    clay.bakeTransformIntoVertices(Matrix.Translation(0, 0.06, 0));
    add("clay", clay, RESOURCE_COLOURS.clay);
    const water = CreateDisc("water", { radius: 0.3, tessellation: 8 }, s);
    water.bakeTransformIntoVertices(Matrix.RotationX(Math.PI / 2).multiply(Matrix.Translation(0, 0.05, 0)));
    add("water", water, RESOURCE_COLOURS.water);

    // Buildings: a sloped lean-to, a hut with a conical roof, and a low frame for sites.
    const leanTo = CreateCylinder("lean_to", { diameter: 1.6, height: 1.8, tessellation: 3 }, s);
    leanTo.bakeTransformIntoVertices(Matrix.RotationZ(Math.PI / 2).multiply(Matrix.Translation(0, 0.4, 0)));
    add("lean_to", leanTo, STRUCTURE_COLOURS.lean_to!);
    const hut = CreateCylinder("brick_hut", { diameterTop: 0, diameterBottom: 2.2, height: 2.2, tessellation: 8 }, s);
    hut.bakeTransformIntoVertices(Matrix.Translation(0, 1.1, 0));
    add("brick_hut", hut, STRUCTURE_COLOURS.brick_hut!);
    const pit = CreateCylinder("store_pit", { diameterTop: 1.8, diameterBottom: 1.4, height: 0.35, tessellation: 10 }, s);
    pit.bakeTransformIntoVertices(Matrix.Translation(0, 0.17, 0));
    add("store_pit", pit, STRUCTURE_COLOURS.store_pit!);
    // A planted field: low rows that rise as the crop grows, berry-coloured once ripe.
    for (const key of ["field", "field_ripe"]) {
      const plot = CreateBox(key, { width: 2.2, height: 0.25, depth: 2.2 }, s);
      plot.bakeTransformIntoVertices(Matrix.Translation(0, 0.125, 0));
      add(key, plot, STRUCTURE_COLOURS[key]!);
    }
    // A pen: a low ring of fence.
    const pen = CreateTorus("pen", { diameter: 3.2, thickness: 0.15, tessellation: 12 }, s);
    pen.bakeTransformIntoVertices(Matrix.Translation(0, 0.35, 0));
    add("pen", pen, STRUCTURE_COLOURS.pen!);
    const site = CreateBox("site", { width: 1.6, height: 0.3, depth: 1.6 }, s);
    site.bakeTransformIntoVertices(Matrix.Translation(0, 0.15, 0));
    add("site", site, STRUCTURE_COLOURS.site!);
  }

  /** Replace everything with an authoritative snapshot. */
  applySnapshot(msg: Extract<ServerMessage, { type: "snapshot" }>): void {
    const firstLoad = this.heights === null || this.heights.w !== msg.terrain.width || this.heights.h !== msg.terrain.height;
    this.buildTerrain(msg.terrain);
    this.populate(msg.entities);
    this.lastTick = msg.status.tick;
    this.applyStatus(msg.status);
    if (firstLoad) {
      this.camera.target = new Vector3(msg.terrain.width / 2, 0, msg.terrain.height / 2);
      this.camera.radius = Math.max(msg.terrain.width, msg.terrain.height) * 0.75;
    }
  }

  applyFrame(msg: Extract<ServerMessage, { type: "frame" }>): void {
    // Frames between ticks repeat the same positions; restarting the slide on them would
    // make movers dash and then wait.
    if (msg.tick !== this.lastTick) {
      this.lastTick = msg.tick;
      // Where each mover is drawn right now; its next slide starts there.
      const reached = this.clock.frame(performance.now());
      for (const m of msg.movers) this.moveTo(m, reached);
    }
    if (msg.resources) {
      for (const [id, q] of msg.resources) {
        const r = this.resources.get(id);
        if (r && r.quantity !== q) {
          r.quantity = q;
          this.writeResource(r);
        }
      }
      for (const g of this.groups.values()) g.flush();
    }
  }

  /** Faint boundary rings around settlements, rebuilt only when they change. */
  private settlementRings = new Map<number, { key: string; mesh: Mesh }>();

  private drawSettlements(list: NonNullable<WorldStatus["population"]["settlements"]>): void {
    if (!this.heights) return;
    const seen = new Set<number>();
    for (const st of list) {
      seen.add(st.id);
      const r = st.radius + 3;
      const key = `${st.x.toFixed(1)},${st.y.toFixed(1)},${r.toFixed(1)}`;
      const old = this.settlementRings.get(st.id);
      if (old?.key === key) continue;
      old?.mesh.dispose(false, true);
      // A flat torus at the centre's height sinks under higher ground, so follow the terrain.
      const path = this.heights.ring(st.x, st.y, r, 0.15).map(([x, y, z]) => new Vector3(x, y, z));
      const mesh = CreateTube(`settlement-${st.id}`, { path, radius: 0.075, tessellation: 6, cap: Mesh.NO_CAP }, this.scene);
      mesh.material = this.material(`settlement-${st.id}`, SETTLEMENT_COLOUR, 0.45);
      mesh.isPickable = false;
      this.settlementRings.set(st.id, { key, mesh });
    }
    for (const [id, ring] of this.settlementRings) {
      if (!seen.has(id)) {
        ring.mesh.dispose(false, true);
        this.settlementRings.delete(id);
      }
    }
  }

  applyStatus(status: WorldStatus): void {
    this.drawSettlements(status.population?.settlements ?? []);
    // Sun height from the logical world clock, never from the browser clock.
    const m = status.minute_of_day;
    this.targetDaylight = Math.max(0, Math.sin((Math.PI * (m - 330)) / 780));
    this.clock.setTickRate(status.paused || status.max_speed ? null : status.base_ticks_per_second * status.speed);
  }

  setSelected(id: EntityId | null): void {
    this.selected = id;
    this.ring.setEnabled(id !== null && (this.movers.has(id) || this.resources.has(id) || this.statics.has(id)));
  }

  setFollow(follow: boolean): void {
    this.follow = follow;
  }

  focus(id: EntityId): void {
    const p = this.positionOf(id);
    if (p) {
      this.camera.target = p.clone();
      this.camera.radius = Math.min(this.camera.radius, 25);
    }
  }

  /** Test and diagnostics hook: number of instances drawn per kind. */
  counts(): Record<string, number> {
    return Object.fromEntries([...this.groups].map(([k, g]) => [k, g.ids.length]));
  }

  /** Test and diagnostics hook: an entity's centre on the canvas in CSS pixels, if drawn. */
  screenPoint(id: EntityId): [number, number] | null {
    const p = this.positionOf(id);
    if (!p) return null;
    const w = this.engine.getRenderWidth();
    const h = this.engine.getRenderHeight();
    const v = Vector3.Project(
      p.add(new Vector3(0, 0.4, 0)),
      Matrix.IdentityReadOnly,
      this.scene.getTransformMatrix(),
      this.camera.viewport.toGlobal(w, h),
    );
    const canvas = this.engine.getRenderingCanvas()!;
    return [(v.x * canvas.clientWidth) / w, (v.y * canvas.clientHeight) / h];
  }

  /** Test and diagnostics hook: where each mover is drawn right now, as [x, y] in tiles. */
  moverPositions(): Record<number, [number, number]> {
    const out: Record<number, [number, number]> = {};
    for (const id of this.movers.keys()) {
      const p = this.positionOf(id)!;
      out[id] = [p.x, p.z];
    }
    return out;
  }

  private positionOf(id: EntityId): Vector3 | null {
    const m = this.movers.get(id);
    if (m) return Vector3.Lerp(m.from, m.to, this.alpha());
    return this.resources.get(id)?.pos ?? this.statics.get(id) ?? null;
  }

  private buildTerrain(grid: TerrainGrid): void {
    this.terrainMesh?.dispose();
    const hf = new HeightField(grid);
    this.heights = hf;
    const n = grid.width * grid.height;
    const positions = new Float32Array(n * 12);
    const colours = new Float32Array(n * 16);
    const indices = new Uint32Array(n * 6);
    for (let y = 0; y < grid.height; y++) {
      for (let x = 0; x < grid.width; x++) {
        const t = y * grid.width + x;
        const corners: [number, number][] = [
          [x, y],
          [x + 1, y],
          [x + 1, y + 1],
          [x, y + 1],
        ];
        corners.forEach(([cx, cy], k) => positions.set([cx, hf.corner(cx, cy), cy], t * 12 + k * 3));
        const base = TERRAIN_COLOURS[grid.tiles[t] ?? "grass"];
        const f = tint(x, y);
        for (let k = 0; k < 4; k++) colours.set([base[0] * f, base[1] * f, base[2] * f, 1], t * 16 + k * 4);
        const v = t * 4;
        indices.set([v, v + 2, v + 1, v, v + 3, v + 2], t * 6);
      }
    }
    let normals: number[] = [];
    VertexData.ComputeNormals(positions, indices, normals);
    if ((normals[1] ?? 1) < 0) {
      // Winding produced downward normals for this handedness; flip so the surface faces up.
      for (let i = 0; i < indices.length; i += 3) {
        const t = indices[i + 1]!;
        indices[i + 1] = indices[i + 2]!;
        indices[i + 2] = t;
      }
      normals = [];
      VertexData.ComputeNormals(positions, indices, normals);
    }
    const data = new VertexData();
    data.positions = positions;
    data.indices = indices;
    data.colors = colours;
    data.normals = normals;
    const mesh = new Mesh("terrain", this.scene);
    data.applyToMesh(mesh, false);
    const mat = new StandardMaterial("terrain", this.scene);
    mat.specularColor = new Color3(0.02, 0.02, 0.02);
    mesh.material = mat;
    mesh.isPickable = true;
    mesh.freezeWorldMatrix();
    this.terrainMesh = mesh;
  }

  private groupKey(e: EntityRecord): string {
    switch (e.body.type) {
      case "human":
        return "human";
      case "animal":
        return e.body.species;
      case "resource":
        return e.body.kind;
      case "structure":
        if (e.body.complete && e.body.crop) return e.body.crop.ripe > 0 ? "field_ripe" : "field";
        return e.body.complete && this.groups.has(e.body.kind) ? e.body.kind : "site";
    }
  }

  private populate(entities: EntityRecord[]): void {
    const byGroup = new Map<string, EntityRecord[]>();
    for (const e of entities) {
      const k = this.groupKey(e);
      const list = byGroup.get(k);
      if (list) list.push(e);
      else byGroup.set(k, [e]);
    }
    this.movers.clear();
    this.resources.clear();
    this.statics.clear();
    for (const [key, group] of this.groups) {
      const list = byGroup.get(key) ?? [];
      group.reset(list.map((e) => e.id));
      list.forEach((e, slot) => {
        const pos = this.ground(e.position.x, e.position.y);
        if (e.body.type === "structure") {
          // Static: placed once per snapshot. A site rises with its progress.
          const crop = e.body.complete ? e.body.crop : undefined;
          const h = crop ? 0.3 + 1.2 * crop.growth : e.body.complete ? 1 : 0.4 + 2.6 * e.body.progress;
          Matrix.ComposeToRef(new Vector3(1, h, 1), Quaternion.Identity(), pos, this.tmp);
          group.set(slot, this.tmp);
          this.statics.set(e.id, pos);
        } else if (e.body.type === "resource") {
          const r: ResourceState = {
            group,
            slot,
            pos,
            capacity: e.body.capacity,
            quantity: e.body.quantity,
            baseScale: 0.85 + ((e.id * 2654435761) % 1000) / 1000 * 0.3,
          };
          this.resources.set(e.id, r);
          this.writeResource(r);
        } else {
          const target = e.locomotion?.target;
          const to = target ? this.ground(target.x, target.y) : pos;
          this.movers.set(e.id, { group, slot, from: pos, to: pos.clone(), yaw: Math.atan2(to.x - pos.x, to.z - pos.z), scale: 1 });
        }
      });
      group.flush();
    }
    this.clock.reset();
    this.lastTick = -1;
    this.setSelected(this.selected);
  }

  private ground(x: number, y: number): Vector3 {
    return new Vector3(x, this.heights?.at(x, y) ?? 0, y);
  }

  private moveTo(m: MoverDto, reached: number): void {
    const s = this.movers.get(m.id);
    if (!s) return;
    s.from = Vector3.Lerp(s.from, s.to, reached);
    s.to = this.ground(m.x, m.y);
    if (Vector3.Distance(s.from, s.to) > MAX_SLIDE_TILES) s.from = s.to.clone();
    const dx = s.to.x - s.from.x;
    const dz = s.to.z - s.from.z;
    if (dx * dx + dz * dz > 1e-4) s.yaw = Math.atan2(dx, dz);
  }

  private writeResource(r: ResourceState): void {
    const fill = r.capacity > 0 ? Math.min(1, r.quantity / r.capacity) : 1;
    const scale = r.baseScale * (0.25 + 0.75 * fill);
    Matrix.ComposeToRef(new Vector3(scale, scale, scale), Quaternion.Identity(), r.pos, this.tmp);
    r.group.set(r.slot, this.tmp);
  }

  private alpha(): number {
    return this.clock.alpha(performance.now());
  }

  /** Per render frame: interpolate movers, move the selection ring, ease lighting. */
  private animate(): void {
    const a = this.alpha();
    const q = new Quaternion();
    const one = new Vector3(1, 1, 1);
    const touched = new Set<InstanceGroup>();
    for (const s of this.movers.values()) {
      const p = Vector3.Lerp(s.from, s.to, a);
      Quaternion.RotationYawPitchRollToRef(s.yaw, 0, 0, q);
      Matrix.ComposeToRef(one, q, p, this.tmp);
      s.group.set(s.slot, this.tmp);
      touched.add(s.group);
    }
    for (const g of touched) g.flush();

    if (this.selected !== null) {
      const p = this.positionOf(this.selected);
      if (p) {
        this.ring.position.set(p.x, p.y + 0.08, p.z);
        if (this.follow) this.camera.target = Vector3.Lerp(this.camera.target, p, 0.1);
      }
    }

    const dt = this.engine.getDeltaTime() / 1000;
    this.daylight += (this.targetDaylight - this.daylight) * Math.min(1, dt * 2);
    const d = this.daylight;
    this.hemi.intensity = 0.5 + 0.4 * d;
    this.sun.intensity = 0.15 + 0.75 * d;
    this.scene.clearColor.set(0.1 + 0.45 * d, 0.13 + 0.57 * d, 0.22 + 0.63 * d, 1);
  }
}
