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
import { TransformNode } from "@babylonjs/core/Meshes/transformNode";
import { VertexData } from "@babylonjs/core/Meshes/mesh.vertexData";
import { Scene } from "@babylonjs/core/scene";
import type { ActivityKind, EntityId, EntityRecord, MoverDto, ServerMessage, TerrainGrid, WorldStatus } from "../net/protocol";
import { HUMAN_COLOUR, RESOURCE_COLOURS, SELECTION_COLOUR, SETTLEMENT_COLOUR, SPECIES_COLOURS, STRUCTURE_COLOURS } from "./palette";
import { FrameClock, MAX_SLIDE_TILES } from "./interp";
import { HeightField, tileColour } from "./terrain";
import { ageScale, chooseClip, HUMAN_SCALE, loadHumanModel, type ClipName } from "./humans";
import { animalAgeScale, ANIMALS, chooseAnimalClip, loadAnimalModel, type AnimalClip } from "./animals";
import { vatLocal, vatOffsetFor, type ClipChoice, type VatModel } from "./vat";
import type { Species } from "../net/protocol";
import { bootFrameGate, bootStep } from "../ui/boot";

type Rgb = [number, number, number];

/** One base mesh drawn as many thin instances (one draw call per kind). */
class InstanceGroup {
  ids: EntityId[] = [];
  index = new Map<EntityId, number>();
  matrices = new Float32Array(0);
  /** Extra per-instance attributes (name -> floats per instance), such as VAT settings. */
  readonly attrs = new Map<string, Float32Array>();
  private readonly dirty = new Set<string>();

  constructor(
    readonly mesh: Mesh,
    private readonly strides: Record<string, number> = {},
  ) {
    mesh.thinInstanceEnablePicking = true;
    mesh.isPickable = true;
    mesh.alwaysSelectAsActiveMesh = true;
  }

  reset(ids: EntityId[]): void {
    this.ids = ids;
    this.index = new Map(ids.map((id, i) => [id, i]));
    this.matrices = new Float32Array(ids.length * 16);
    this.mesh.thinInstanceSetBuffer("matrix", this.matrices, 16, false);
    for (const [name, stride] of Object.entries(this.strides)) {
      const buf = new Float32Array(ids.length * stride);
      this.attrs.set(name, buf);
      this.mesh.thinInstanceSetBuffer(name, buf, stride, false);
    }
    this.mesh.setEnabled(ids.length > 0);
  }

  set(i: number, m: Matrix): void {
    m.copyToArray(this.matrices, i * 16);
  }

  setAttr(name: string, i: number, values: ArrayLike<number>): void {
    const buf = this.attrs.get(name);
    if (!buf) return;
    buf.set(values, i * values.length);
    this.dirty.add(name);
  }

  flush(): void {
    if (!this.ids.length) return;
    this.mesh.thinInstanceBufferUpdated("matrix");
    for (const name of this.dirty) this.mesh.thinInstanceBufferUpdated(name);
    this.dirty.clear();
  }
}

/** Animation state of one person or animal drawn with a rigged model. */
interface FigureAnim {
  /** Group key of the figure kind: "human" or a species. */
  key: string;
  activity?: ActivityKind;
  injured: boolean;
  tired: boolean;
  clip: string | null;
  rate: number;
  offset: number;
  /** True while the chosen clip is a locomotion clip. */
  moving: boolean;
  /** Smoothed ground speed in world units per second. */
  speed: number;
}

/** A kind of figure drawn from a baked model: people, or one animal species. */
interface FigureKind {
  model: VatModel;
  /** World units per model metre for a full-grown figure. */
  unitsPerMetre: number;
  choose: (anim: FigureAnim, speedMetres: number, id: number) => ClipChoice;
}

const LOCOMOTION = new Set(["walk", "run", "walk_carry", "injured"]);

/** Instance attributes of rigged models: VAT settings and a colour multiplier. */
const VAT_ATTR = "bakedVertexAnimationSettingsInstanced";

interface MoverState {
  group: InstanceGroup;
  slot: number;
  from: Vector3;
  to: Vector3;
  yaw: number;
  scale: number;
  anim?: FigureAnim;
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
  /** Floating ring above a selected person or animal; its bright arc shows health. */
  private readonly halo: TransformNode;
  private haloArc: Mesh | null = null;
  private readonly haloArcMat: StandardMaterial;
  /** Health the arc was last built for; null when unknown. */
  private haloHealth: number | null = null;
  private selectedHealth: number | null = null;
  /** Top of each base mesh in its own units, to float the halo just above the head. */
  private readonly meshTops = new WeakMap<Mesh, number>();
  private readonly clock = new FrameClock(250);
  /** Tick of the last frame whose positions were applied. */
  private lastTick = -1;
  private selected: EntityId | null = null;
  private follow = false;
  private daylight = 1;
  private targetDaylight = 1;
  private readonly tmp = new Matrix();
  /** Rigged models by group key, once loaded; until then (or if one fails) the simple shape stays. */
  private readonly figures = new Map<string, FigureKind>();
  private lastEntities: EntityRecord[] = [];
  private worldTick = 0;
  private ticksPerDay = 1440;
  /** When the last frame with a new tick arrived (performance.now ms). */
  private lastFrameAt = 0;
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

    this.halo = new TransformNode("halo", this.scene);
    const back = CreateTorus("halo-back", { diameter: 2, thickness: 0.22, tessellation: 40 }, this.scene);
    const backMat = new StandardMaterial("halo-back", this.scene);
    backMat.disableLighting = true;
    backMat.emissiveColor = new Color3(0.08, 0.08, 0.08);
    backMat.alpha = 0.55;
    back.material = backMat;
    this.haloArcMat = new StandardMaterial("halo-arc", this.scene);
    this.haloArcMat.disableLighting = true;
    for (const m of [back]) {
      m.parent = this.halo;
      m.isPickable = false;
      // Drawn after the world with a fresh depth buffer, so trees and hills never hide it.
      m.renderingGroupId = 1;
    }
    this.halo.setEnabled(false);
    this.buildHaloArc(null);

    this.createGroups();
    // The loading screen fades only after a frame with the land and figures has been drawn.
    bootFrameGate((done) => this.scene.onAfterRenderObservable.addOnce(() => done()));
    loadHumanModel(this.scene)
      .then((model) => {
        this.useFigure("human", {
          model: model as VatModel,
          unitsPerMetre: HUMAN_SCALE,
          choose: (h, speed, id) =>
            chooseClip({ activity: h.activity, speed, injured: h.injured, tired: h.tired, id, current: h.clip as ClipName | null }),
        });
        bootStep("people");
      })
      .catch((err: unknown) => {
        console.warn("[srishti] human model unavailable, keeping simple figures:", err);
        bootStep("people", "failed");
      });
    const animals = (Object.keys(ANIMALS) as Species[]).map((species) => {
      const spec = ANIMALS[species];
      return loadAnimalModel(this.scene, species).then(
        (model) => {
          this.useFigure(species, {
            model: model as VatModel,
            unitsPerMetre: spec.unitsPerMetre,
            choose: (h, speed) => chooseAnimalClip(spec, { activity: h.activity, speed, current: h.clip as AnimalClip | null }),
          });
          return true;
        },
        (err: unknown) => {
          console.warn(`[srishti] ${species} model unavailable, keeping simple figures:`, err);
          return false;
        },
      );
    });
    void Promise.all(animals).then((ok) => bootStep("animals", ok.every(Boolean) ? "done" : "failed"));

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
    // A workshop: an open-sided shed with a flat roof on a low frame.
    const shed = CreateBox("workshop", { width: 2.2, height: 1.4, depth: 1.6 }, s);
    shed.bakeTransformIntoVertices(Matrix.Translation(0, 0.7, 0));
    add("workshop", shed, STRUCTURE_COLOURS.workshop!);
    // A kiln: a squat dome of clay with a chimney.
    const kiln = CreateCylinder("kiln", { diameterTop: 0.5, diameterBottom: 1.6, height: 1.5, tessellation: 10 }, s);
    kiln.bakeTransformIntoVertices(Matrix.Translation(0, 0.75, 0));
    add("kiln", kiln, STRUCTURE_COLOURS.kiln!);
    const site = CreateBox("site", { width: 1.6, height: 0.3, depth: 1.6 }, s);
    site.bakeTransformIntoVertices(Matrix.Translation(0, 0.15, 0));
    add("site", site, STRUCTURE_COLOURS.site!);
  }

  /** Swap a simple shape for its rigged model and redraw the figures already shown. */
  private useFigure(key: string, kind: FigureKind): void {
    if (this.scene.isDisposed) return;
    this.figures.set(key, kind);
    const old = this.groups.get(key);
    const group = new InstanceGroup(kind.model.mesh, { [VAT_ATTR]: 4, color: 4 });
    this.groups.set(key, group);
    old?.mesh.dispose(false, true);
    if (this.lastEntities.length) {
      this.populate(this.lastEntities);
      this.lastTick = this.worldTick;
    } else group.reset([]);
  }

  /** Seconds on the VAT clock. Kept small so float32 phase maths stays exact in the shader. */
  private vatTime(): number {
    return 1000 + ((performance.now() / 1000) % 3600);
  }

  /** Pick and apply a clip for one figure; keeps the pose when only the speed changes. */
  private animateFigure(s: MoverState, speedUnits: number): void {
    const h = s.anim;
    const kind = h ? this.figures.get(h.key) : undefined;
    if (!h || !kind) return;
    const model = kind.model;
    const id = s.group.ids[s.slot]!;
    const choice = kind.choose(h, speedUnits / (kind.unitsPerMetre * s.scale), id);
    const rate = Math.round(choice.rate * 10) / 10;
    if (choice.clip === h.clip && Math.abs(rate - h.rate) < 0.15) return;
    const range = model.clips[choice.clip]!;
    const t = this.vatTime();
    const fps = model.fps * rate;
    let offset: number;
    if (choice.clip === h.clip) {
      offset = vatOffsetFor(range, fps, t, vatLocal(range, model.fps * h.rate, h.offset, t));
    } else {
      // Desynchronise identical clips across people so a crowd does not move in lockstep.
      const n = range.end - range.start;
      offset = vatOffsetFor(range, fps, t, ((id * 7919) % 1000) / 1000 * n);
    }
    h.clip = choice.clip;
    h.rate = rate;
    h.offset = offset;
    h.moving = LOCOMOTION.has(choice.clip);
    s.group.setAttr(VAT_ATTR, s.slot, [range.start, range.end, offset, fps]);
  }

  /** Replace everything with an authoritative snapshot. */
  applySnapshot(msg: Extract<ServerMessage, { type: "snapshot" }>): void {
    const firstLoad = this.heights === null || this.heights.w !== msg.terrain.width || this.heights.h !== msg.terrain.height;
    this.worldTick = msg.status.tick;
    this.ticksPerDay = msg.status.ticks_per_day || 1440;
    this.lastEntities = msg.entities;
    // A new snapshot may come over a new connection that does not know the view yet.
    this.viewSent = null;
    this.buildTerrain(msg.terrain);
    this.populate(msg.entities);
    bootStep("land");
    this.lastTick = msg.status.tick;
    this.applyStatus(msg.status);
    if (firstLoad) {
      this.camera.target = new Vector3(msg.terrain.width / 2, 0, msg.terrain.height / 2);
      this.camera.radius = Math.max(msg.terrain.width, msg.terrain.height) * 0.75;
    }
  }

  /**
   * Births, deaths and new or changed buildings (M6b). Movers keep the place they are drawn
   * at; the instance buffers are rebuilt locally, with no snapshot from the host.
   */
  applyChanges(spawned: EntityRecord[], despawned: EntityId[]): void {
    const gone = new Set(despawned);
    const fresh = new Map(spawned.map((e) => [e.id, e]));
    const a = this.alpha();
    const next: EntityRecord[] = [];
    for (const e of this.lastEntities) {
      if (gone.has(e.id) || fresh.has(e.id)) continue;
      const m = this.movers.get(e.id);
      if (m && e.locomotion) {
        const p = Vector3.Lerp(m.from, m.to, a);
        next.push({ ...e, position: { x: p.x, y: p.z }, locomotion: { ...e.locomotion, target: { x: m.to.x, y: m.to.z } } });
      } else next.push(e);
    }
    for (const e of fresh.values()) next.push(e);
    next.sort((x, y) => x.id - y.id);
    this.lastEntities = next;
    this.populate(next);
  }

  applyFrame(msg: Extract<ServerMessage, { type: "frame" }>): void {
    // Frames between ticks repeat the same positions; restarting the slide on them would
    // make movers dash and then wait.
    if (msg.tick !== this.lastTick) {
      this.lastTick = msg.tick;
      // Where each mover is drawn right now; its next slide starts there.
      this.lastFrameAt = performance.now();
      const reached = this.clock.frame(this.lastFrameAt);
      this.worldTick = msg.tick;
      // Frames carry only movers that changed (M6b); the rest carry on from where they are
      // drawn, so the restarted clock does not pull them back.
      const listed = new Set<EntityId>();
      for (const m of msg.movers) {
        listed.add(m.id);
        this.moveTo(m, reached);
      }
      for (const [id, s] of this.movers) if (!listed.has(id)) s.from = Vector3.Lerp(s.from, s.to, reached);
      for (const key of this.figures.keys()) this.groups.get(key)?.flush();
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
    if (id !== this.selected) this.setSelectedHealth(null);
    this.selected = id;
    const mover = id !== null && this.movers.has(id);
    this.halo.setEnabled(mover);
    this.ring.setEnabled(!mover && id !== null && (this.resources.has(id) || this.statics.has(id)));
  }

  /** Health of the selected person or animal (0..1), or null while unknown. */
  setSelectedHealth(health: number | null): void {
    this.selectedHealth = health === null || !Number.isFinite(health) ? null : Math.min(1, Math.max(0, health));
    const h = this.selectedHealth;
    const old = this.haloHealth;
    if (h === null ? old !== null : old === null || Math.abs(h - old) >= 0.01 || healthBand(h) !== healthBand(old)) this.buildHaloArc(h);
  }

  /** The bright part of the halo: a full ring when health is unknown, else an arc of `health` turns. */
  private buildHaloArc(health: number | null): void {
    this.haloArc?.dispose(false, false);
    this.haloArc = null;
    this.haloHealth = health;
    const sweep = health === null ? 1 : health;
    this.haloArcMat.emissiveColor = new Color3(...(health === null ? SELECTION_COLOUR : HEALTH_COLOURS[healthBand(health)]));
    if (sweep < 0.02) return;
    const steps = Math.max(2, Math.ceil(64 * sweep));
    const path: Vector3[] = [];
    for (let i = 0; i <= steps; i++) {
      const a = (i / steps) * sweep * Math.PI * 2;
      path.push(new Vector3(Math.cos(a), 0, Math.sin(a)));
    }
    const arc = CreateTube("halo-arc", { path, radius: 0.15, tessellation: 8, cap: Mesh.CAP_ALL }, this.scene);
    arc.material = this.haloArcMat;
    arc.parent = this.halo;
    arc.isPickable = false;
    arc.renderingGroupId = 1;
    this.haloArc = arc;
  }

  /** Height of a mover's head above its feet in world units, and a halo radius to match. */
  private headOf(s: MoverState): { top: number; radius: number } {
    const kind = s.anim ? this.figures.get(s.anim.key) : undefined;
    let h: number;
    if (kind && s.group.mesh === kind.model.mesh) {
      // Baked models: a known standing height, scaled like the instance.
      h = (FIGURE_HEIGHT_M[s.anim!.key] ?? 1) * kind.unitsPerMetre * s.scale;
    } else {
      let top = this.meshTops.get(s.group.mesh);
      if (top === undefined) {
        const pos = s.group.mesh.getVerticesData("position");
        top = 0;
        if (pos) for (let i = 1; i < pos.length; i += 3) top = Math.max(top, pos[i]!);
        this.meshTops.set(s.group.mesh, top);
      }
      h = top;
    }
    return { top: h, radius: Math.min(0.4, Math.max(0.12, h * 0.28)) };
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

  /** Where the camera looks, in tiles, how far out it is and its heading, for the minimap. */
  view(): { x: number; y: number; radius: number; alpha: number } {
    const t = this.camera.target;
    return { x: t.x, y: t.z, radius: this.camera.radius, alpha: this.camera.alpha };
  }

  /** Moves the camera to look at a tile, keeping its distance and angle. */
  lookAt(x: number, y: number): void {
    this.follow = false;
    this.camera.target = new Vector3(x, this.heights?.at(x, y) ?? 0, y);
  }

  /** Zooms in (factor < 1) or out (factor > 1) within the camera's limits. */
  zoomBy(factor: number): void {
    const c = this.camera;
    c.radius = Math.min(c.upperRadiusLimit ?? 220, Math.max(c.lowerRadiusLimit ?? 6, c.radius * factor));
  }

  /** Back to the whole-world view the first snapshot set up. */
  resetView(): void {
    const h = this.heights;
    if (!h) return;
    this.follow = false;
    this.camera.target = new Vector3(h.w / 2, 0, h.h / 2);
    this.camera.radius = Math.max(h.w, h.h) * 0.75;
    this.camera.alpha = -Math.PI / 2;
    this.camera.beta = 0.9;
  }

  /** Diagnostics hook (screenshots, tests): place the camera; x and z in tiles, y on the ground. */
  setCamera(v: { x: number; z: number; radius: number; alpha?: number; beta?: number }): void {
    this.follow = false;
    const y = this.heights ? this.heights.at(v.x, v.z) : 0;
    this.camera.target = new Vector3(v.x, y, v.z);
    this.camera.radius = v.radius;
    if (v.alpha !== undefined) this.camera.alpha = v.alpha;
    if (v.beta !== undefined) this.camera.beta = v.beta;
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

  /** Test and diagnostics hook: the clip each person drawn with the human model is playing. */
  humanClips(): Record<number, string> {
    const out: Record<number, string> = {};
    for (const [id, s] of this.movers) if (s.anim?.clip) out[id] = s.anim.clip;
    return out;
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
        const [r, g, b] = tileColour(grid.tiles[t] ?? "grass", grid.elevation[t] ?? 0, x, y);
        for (let k = 0; k < 4; k++) colours.set([r, g, b, 1], t * 16 + k * 4);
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
          const mover: MoverState = { group, slot, from: pos, to: pos.clone(), yaw: Math.atan2(to.x - pos.x, to.z - pos.z), scale: 1 };
          const kind = this.figures.get(key);
          if (kind && group.mesh === kind.model.mesh && (e.body.type === "human" || e.body.type === "animal")) {
            const years = Math.max(0, (this.worldTick - e.body.birth_tick) / this.ticksPerDay / 365);
            const anim: FigureAnim = { key, injured: false, tired: false, clip: null, rate: 1, offset: 0, moving: false, speed: 0 };
            if (e.body.type === "human") {
              const strength = e.human?.genome.strength ?? 0.5;
              // Stronger people are a little larger; age scales children down.
              mover.scale = ageScale(years) * (0.94 + 0.12 * strength);
              anim.activity = e.human?.activity.kind;
              anim.injured = (e.human?.vitals.health ?? 1) < 0.4;
              anim.tired = (e.human?.needs.fatigue ?? 0) > 0.8;
              group.setAttr("color", slot, humanTint(e.id));
            } else {
              mover.scale = animalAgeScale(ANIMALS[e.body.species], years) * (0.93 + ((e.id * 2654435761) % 1000) / 1000 * 0.14);
              anim.activity = e.animal?.activity.kind;
              group.setAttr("color", slot, animalTint(e.id));
            }
            mover.anim = anim;
            this.movers.set(e.id, mover);
            this.animateFigure(mover, 0);
          } else this.movers.set(e.id, mover);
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
    if (s.anim) {
      if (m.a) s.anim.activity = m.a;
      // Stopped means the host's position did not change this tick. Frame gaps jitter, so
      // smooth the speed while walking rather than trusting a single frame.
      const raw = Math.hypot(dx, dz) / (this.clock.interval() / 1000);
      s.anim.speed = raw < 1e-3 ? 0 : s.anim.moving ? s.anim.speed * 0.5 + raw * 0.5 : raw;
      this.animateFigure(s, s.anim.speed);
    }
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
  /** Told the part of the map in view when the camera settles somewhere new (M6b). */
  onView: ((rect: { x0: number; y0: number; x1: number; y1: number }) => void) | null = null;
  private viewSent: { x0: number; y0: number; x1: number; y1: number } | null = null;
  private viewCheckedAt = 0;

  private reportView(now: number): void {
    if (!this.onView || now - this.viewCheckedAt < 1000) return;
    this.viewCheckedAt = now;
    // The ground the camera can see, roughly: a square around its target that grows with
    // distance, generous enough for a tilted view.
    const t = this.camera.target;
    const half = this.camera.radius * 1.5;
    const rect = { x0: t.x - half, y0: t.z - half, x1: t.x + half, y1: t.z + half };
    const v = this.viewSent;
    const step = half * 0.25;
    if (v && Math.abs(v.x0 - rect.x0) < step && Math.abs(v.y0 - rect.y0) < step && Math.abs(v.x1 - rect.x1) < step && Math.abs(v.y1 - rect.y1) < step) return;
    this.viewSent = rect;
    this.onView(rect);
  }

  private animate(): void {
    const a = this.alpha();
    const q = new Quaternion();
    const size = new Vector3(1, 1, 1);
    const touched = new Set<InstanceGroup>();
    const vt = this.vatTime();
    for (const k of this.figures.values()) k.model.manager.time = vt;
    const now = performance.now();
    this.reportView(now);
    for (const s of this.movers.values()) {
      const p = Vector3.Lerp(s.from, s.to, a);
      Quaternion.RotationYawPitchRollToRef(s.yaw, 0, 0, q);
      const kind = s.anim ? this.figures.get(s.anim.key) : undefined;
      if (s.anim && kind) {
        size.setAll(kind.unitsPerMetre * s.scale);
        // No new tick for well over a frame interval (paused or stalled): stop walking. Do not
        // stop just because a slide ended; the next frame is usually a moment away, and
        // stopping in between makes walkers flicker into their work pose every tick.
        if (s.anim.moving && now - this.lastFrameAt > Math.max(1500, 2.5 * this.clock.interval())) {
          s.anim.speed = 0;
          this.animateFigure(s, 0);
        }
      } else size.setAll(1);
      Matrix.ComposeToRef(size, q, p, this.tmp);
      s.group.set(s.slot, this.tmp);
      touched.add(s.group);
    }
    for (const g of touched) g.flush();

    if (this.selected !== null) {
      const p = this.positionOf(this.selected);
      const m = this.movers.get(this.selected);
      if (p && m) {
        const { top, radius } = this.headOf(m);
        const bob = Math.sin(now / 450) * radius * 0.08;
        this.halo.position.set(p.x, p.y + top + radius * 0.35 + bob, p.z);
        this.halo.scaling.setAll(radius);
        // Start the arc on the far side of the ring from the camera, so it reads like a dial.
        this.halo.rotation.y = -(this.camera.alpha + Math.PI);
      }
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

/** Standing height in model metres of each rigged figure, to float the halo over the head. */
const FIGURE_HEIGHT_M: Record<string, number> = { human: 1.75, deer: 1.35, boar: 0.85, wolf: 0.85, rabbit: 0.3 };

const HEALTH_COLOURS: Record<0 | 1 | 2, Rgb> = {
  0: [0.95, 0.28, 0.22],
  1: [1, 0.72, 0.18],
  2: [0.35, 0.9, 0.42],
};

/** 0 poor (under 30 %), 1 weak (under 60 %), 2 well. */
export function healthBand(h: number | null): 0 | 1 | 2 {
  if (h === null || h >= 0.6) return 2;
  return h >= 0.3 ? 1 : 0;
}

/** A stable per-person colour multiplier: varies skin and cloth tone a little, never hue-shifts far. */
export function humanTint(id: number): [number, number, number, number] {
  const h = Math.imul(id ^ 0x9e3779b9, 2654435761) >>> 0;
  const tone = 0.8 + ((h & 0xff) / 255) * 0.35;
  const warm = (((h >>> 8) & 0xff) / 255 - 0.5) * 0.08;
  return [tone * (1 + warm), tone, tone * (1 - warm), 1];
}

/** A slight per-animal variation in coat brightness. */
export function animalTint(id: number): [number, number, number, number] {
  const h = Math.imul(id ^ 0x85ebca6b, 2654435761) >>> 0;
  const tone = 0.85 + ((h & 0xff) / 255) * 0.3;
  return [tone, tone, tone, 1];
}
