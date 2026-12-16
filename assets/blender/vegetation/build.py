"""Builds the Unity client's trees, bushes and ferns. Own work, no outside sources.

    blender --background --factory-startup --python assets/blender/vegetation/build.py [-- quick]

Writes into apps/unity/Assets/Srishti/Art:
  Models/Vegetation/Vegetation.fbx   every plant in versions 0 (near) to 2 (far, and for shadows)
  Vegetation/Leaves.png              twigs, 4 x 2 cells: colour and shape
  Vegetation/LeafSurface.png         the twigs' slopes, and how much light passes through
  Vegetation/Bark*.png               bark colour, with its height in alpha
  Vegetation/Far.png, FarNormal.png  plants seen from 4 sides at 4 heights, for far away
  Vegetation/Far.json                where the far pictures belong
"quick" skips the far pictures.

Vertex colours: red is open sky (0 deep in the crown), green a number for each main branch, blue how
freely it moves (0 at the stem), alpha a number for each twig, by which leaves fall in autumn.
"""
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

ART = Path(__file__).resolve().parents[3] / "apps/unity/Assets/Srishti/Art"
OUT = ART / "Vegetation"
MODELS = ART / "Models/Vegetation"
QUICK = "quick" in sys.argv
CELL, COLUMNS, ROWS = 512, 4, 2
UP = np.array([0.0, 0, 1])
scene = bpy.context.scene


def unit(v):
    v = np.asarray(v, float)
    return v / max(np.linalg.norm(v), 1e-9)


# ------------------------------------------------------------------ pictures
def save(path, rgba):
    """Rows run from the bottom up, as Blender keeps them."""
    h, w = rgba.shape[:2]
    image = bpy.data.images.new(path.stem, w, h, alpha=True, float_buffer=False)
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    image.pixels.foreach_set(np.clip(rgba, 0, 1).astype(np.float32).ravel())
    image.filepath_raw = str(path)
    image.file_format = "PNG"
    image.save()
    bpy.data.images.remove(image)
    print(path.name, f"{path.stat().st_size / 1e6:.1f} MB")


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def bleed(rgb, alpha, passes=24):
    """Carries colour out past the edges, so small versions get no dark rims."""
    known = alpha > 0.4
    rgb = np.where(known[..., None], rgb, 0)
    mean = rgb[known].mean(0) if known.any() else np.zeros(3)
    for _ in range(passes):
        total, n = np.zeros_like(rgb), np.zeros(alpha.shape)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            total += np.roll(rgb * known[..., None], (dy, dx), (0, 1))
            n += np.roll(known, (dy, dx), (0, 1))
        new = ~known & (n > 0)
        rgb[new] = total[new] / n[new][:, None]
        known = known | new
    rgb[~known] = mean
    return rgb


def render(size, samples):
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.cycles.transparent_max_bounces = 64
    scene.cycles.max_bounces = 0
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "32"
    path = Path(bpy.app.tempdir) / "plant.exr"
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(str(path))
    image.colorspace_settings.name = "Non-Color"
    data = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(data)
    bpy.data.images.remove(image)
    data = data.reshape(size, size, 4)
    alpha = data[..., 3]
    return data[..., :3] / np.maximum(alpha, 1e-4)[..., None], alpha


def camera():
    if scene.camera is None:
        scene.camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
        scene.collection.objects.link(scene.camera)
        scene.camera.data.type = "ORTHO"
        scene.camera.data.clip_end = 1000
    return scene.camera


def shows(attribute, occlusion=False):
    """A material that shows one of the mesh's attributes as it is."""
    material = bpy.data.materials.new(attribute)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    read = nodes.new("ShaderNodeAttribute")
    read.attribute_name = attribute
    emit = nodes.new("ShaderNodeEmission")
    out = nodes.new("ShaderNodeOutputMaterial")
    colour = read.outputs["Color"]
    if occlusion:
        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 8
        ao.inputs["Distance"].default_value = 0.12
        ramp = nodes.new("ShaderNodeMapRange")
        ramp.inputs["To Min"].default_value = 0.35
        links.new(ao.outputs["AO"], ramp.inputs["Value"])
        scale = nodes.new("ShaderNodeVectorMath")
        scale.operation = "SCALE"
        links.new(colour, scale.inputs[0])
        links.new(ramp.outputs["Result"], scale.inputs["Scale"])
        colour = scale.outputs["Vector"]
    links.new(colour, emit.inputs["Color"])
    links.new(emit.outputs["Emission"], out.inputs["Surface"])
    return material


# ------------------------------------------------------------------ twigs
class Twig:
    """Leaves and stems laid out in a unit square, stem at the middle of the bottom edge."""

    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)
        self.v, self.f, self.c = [], [], []

    def grid(self, points, colours):
        rows, columns = points.shape[:2]
        first = len(self.v)
        self.v.extend(points.reshape(-1, 3))
        self.c.extend(colours.reshape(-1, 3))
        for r in range(rows - 1):
            for k in range(columns - 1):
                a = first + r * columns + k
                self.f.append((a, a + 1, a + columns + 1, a + columns))

    def leaf(self, at, angle, length, width, colour, shape=1.0, tip=1.0, curl=0.25, fold=0.35, z=None, fine=True):
        """angle is from straight up, to the right."""
        rng = self.rng
        n, m = (11, 7) if fine else (4, 3)
        t = np.linspace(0, 1, n)[:, None]
        s = np.linspace(-1, 1, m)[None]
        wide = np.maximum(np.sin(np.pi * t**shape), 0) ** 0.8 * (1 - t * (1 - tip) * 0.6) * width / 2
        x = s * wide
        y = np.repeat(t * length, m, 1)
        lift = fold * np.abs(x) - curl * length * t**2 + 0.02 * length * np.sin(t * 25 + np.abs(s) * 4)
        turn = rng.uniform(-0.5, 0.5)
        x, lift = x * math.cos(turn) - lift * math.sin(turn), x * math.sin(turn) + lift * math.cos(turn)
        c, sn = math.cos(angle), math.sin(angle)
        depth = rng.uniform(0.0, 0.12) if z is None else z
        points = np.stack([at[0] + x * c + y * sn, at[1] - x * sn + y * c, lift + depth], -1)
        rib = np.exp(-((s / 0.13) ** 2)) * (1 - t * 0.6)
        veins = 0.5 + 0.5 * np.cos((t * 9 - np.abs(s) * 1.6) * 2 * np.pi)
        tone = np.asarray(colour) * rng.uniform(0.72, 1.25) * np.array([rng.uniform(0.85, 1.25), 1, rng.uniform(0.7, 1.1)])
        shade = (0.88 + 0.12 * veins + 0.45 * rib) * (1 - 0.18 * np.abs(s) ** 3)
        self.grid(points, shade[..., None] * tone)

    def stem(self, points, r0, r1, colour):
        points = np.asarray(points, float)
        along = np.gradient(points, axis=0)
        side = np.stack([along[:, 1], -along[:, 0]], -1)
        side /= np.maximum(np.linalg.norm(side, axis=1), 1e-9)[:, None]
        r = np.linspace(r0, r1, len(points))[:, None]
        rows = []
        for k in np.linspace(-1, 1, 5):
            rows.append(np.concatenate([points + side * r * k, 0.04 + r * math.sqrt(1 - k * k * 0.98)], 1))
        self.grid(np.stack(rows, 1), np.full((len(points), 5, 3), colour))


def curve(a, b, bend, n=10):
    t = np.linspace(0, 1, n)[:, None]
    a, b = np.asarray(a, float), np.asarray(b, float)
    side = np.array([b[1] - a[1], a[0] - b[0]])
    return a + (b - a) * t + side * bend * np.sin(np.pi * t)


def broad_twig(seed, leaves):
    g = Twig(seed)
    wood, green = (0.10, 0.065, 0.035), (0.075, 0.155, 0.028)
    main = curve((0.5, 0), (0.5 + g.rng.uniform(-0.06, 0.06), 0.74), g.rng.uniform(-0.08, 0.08))
    stems = [main]
    for i, t in enumerate((1, 2, 3, 5, 6)):
        side = 1 if i % 2 else -1
        a = main[t]
        stems.append(curve(a, a + np.array([side * g.rng.uniform(0.2, 0.3), g.rng.uniform(0.16, 0.26)]), side * 0.1, 7))
    for s in stems:
        g.stem(s, 0.008 if s is main else 0.005, 0.003, wood)
    for s in stems:
        n = leaves if s is main else leaves - 2
        for i, t in enumerate(np.linspace(0.3, 1, n)):
            p = s[min(int(t * (len(s) - 1)), len(s) - 1)]
            d = s[-1] - s[0]
            angle = math.atan2(d[0], d[1])
            angle += 0 if i == n - 1 else (1 if i % 2 else -1) * g.rng.uniform(0.6, 1.25)
            room = min(p[0] + 0.02, 1.02 - p[0], 1.02 - p[1]) / max(abs(math.sin(angle)), abs(math.cos(angle)))
            length = min(g.rng.uniform(0.15, 0.225), max(room, 0.1))
            g.leaf(p, angle, length, length * g.rng.uniform(0.46, 0.58), green, shape=0.8, tip=0.7)
    return g


def needle_twig(seed):
    g = Twig(seed)
    wood, green = (0.12, 0.075, 0.04), np.array((0.028, 0.085, 0.034))
    main = curve((0.5, 0), (0.5, 0.93), g.rng.uniform(-0.04, 0.04), 40)
    shoots = [main]
    for i in range(13):
        t = 0.06 + 0.8 * i / 12
        side = 1 if i % 2 else -1
        a = main[int(t * 39)]
        reach = 0.43 * (1 - t) ** 0.65 + 0.05
        shoots.append(curve(a, a + np.array([side * reach, reach * g.rng.uniform(0.5, 0.8)]), side * -0.08, 22))
    for s in shoots:
        g.stem(s, 0.006 if s is main else 0.004, 0.002, wood)
        d = s[-1] - s[0]
        angle = math.atan2(d[0], d[1])
        for t in np.linspace(0.02, 1, int(np.linalg.norm(d) * 105)):
            p = s[int(t * (len(s) - 1))]
            for side in (-1, 1):
                young = 1.0 + 2.8 * max(t - 0.75, 0)
                g.leaf(p, angle + side * g.rng.uniform(0.45, 1.0), g.rng.uniform(0.045, 0.07), 0.0105, green * young,
                       shape=0.7, curl=0.1, fold=0.2, z=g.rng.uniform(0.02, 0.08), fine=False)
    return g


def narrow_twig(seed):
    g = Twig(seed)
    wood, green = (0.16, 0.13, 0.05), (0.10, 0.17, 0.045)
    for x, reach, bend in ((0.5, 0.95, 0.05), (0.36, 0.84, -0.07), (0.65, 0.88, 0.08), (0.24, 0.6, -0.05), (0.78, 0.62, 0.06)):
        s = curve((0.5, 0), (x, reach), bend, 24)
        g.stem(s, 0.005, 0.002, wood)
        for i, t in enumerate(np.linspace(0.16, 1, 17)):
            p = s[int(t * 23)]
            d = s[min(int(t * 23) + 1, 23)] - s[max(int(t * 23) - 1, 0)]
            angle = math.atan2(d[0], d[1]) + (1 if i % 2 else -1) * g.rng.uniform(0.25, 0.65)
            length = min(g.rng.uniform(0.12, 0.17), max(0.06, 0.99 - p[1]))
            g.leaf(p, angle, length, length * 0.2, green, shape=0.75, tip=0.4)
    return g


def bush_twig(seed):
    g = Twig(seed)
    wood, green = (0.13, 0.085, 0.05), (0.07, 0.135, 0.035)
    stems = ((0.5, 0.88, 0.05), (0.22, 0.72, -0.12), (0.78, 0.75, 0.12), (0.1, 0.42, -0.1), (0.9, 0.45, 0.1),
             (0.36, 0.88, -0.03), (0.64, 0.86, 0.04))
    for x, reach, bend in stems:
        s = curve((0.5, 0), (x, reach), bend, 24)
        g.stem(s, 0.006, 0.002, wood)
        for i, t in enumerate(np.linspace(0.22, 1, 15)):
            p = s[int(t * 23)]
            angle = math.atan2(x - 0.5, reach) + (1 if i % 2 else -1) * g.rng.uniform(0.5, 1.4) * (t < 1)
            length = g.rng.uniform(0.075, 0.115)
            g.leaf(p, angle, length, length * 0.62, green, shape=0.85, tip=0.8)
    return g


def fern_frond(seed):
    g = Twig(seed)
    wood, green = (0.12, 0.12, 0.03), (0.06, 0.17, 0.03)
    main = curve((0.5, 0), (0.5, 0.97), 0.03, 60)
    g.stem(main, 0.007, 0.002, wood)
    for t in np.linspace(0.14, 0.98, 30):
        reach = 0.3 * min((t / 0.3) ** 0.7, 1) * (1 - ((t - 0.3) / 0.7 if t > 0.3 else 0) ** 1.4) + 0.012
        p = main[int(t * 59)]
        for side in (-1, 1):
            s = curve(p, p + np.array([side * reach, reach * 0.28]), side * -0.06, 14)
            g.stem(s, 0.003, 0.0012, green)
            for k in np.linspace(0.06, 1, max(int(reach * 60), 3)):
                q = s[int(k * 13)]
                for way in (-1, 1):
                    size = 0.036 * (1 - 0.65 * k) + 0.006
                    g.leaf(q, side * 1.3 + way * 1.15, size, size * 0.5, green, shape=0.8, curl=0.1, z=0.03, fine=False)
    return g


def twig_sheets():
    made = [broad_twig(1, 9), broad_twig(5, 8), needle_twig(2), needle_twig(3),
            narrow_twig(4), narrow_twig(6), bush_twig(7), fern_frond(8)]
    h, w = ROWS * CELL, COLUMNS * CELL
    colour, surface = np.zeros((h, w, 4)), np.zeros((h, w, 4))
    cam = camera()
    cam.data.ortho_scale = 1.03
    cam.matrix_world = Matrix.Translation((0.5, 0.5, 5))
    for i, g in enumerate(made):
        mesh = bpy.data.meshes.new("twig")
        mesh.from_pydata([tuple(map(float, p)) for p in g.v], [], g.f)
        mesh.shade_smooth()
        mesh.attributes.new("col", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", np.asarray(g.c, np.float32).ravel())
        n = np.empty(len(mesh.vertices) * 3, np.float32)
        mesh.vertex_normals.foreach_get("vector", n)
        n = n.reshape(-1, 3)
        n[n[:, 2] < 0] *= -1
        mesh.attributes.new("nrm", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", (n * 0.5 + 0.5).ravel())
        thing = bpy.data.objects.new("twig", mesh)
        scene.collection.objects.link(thing)
        mesh.materials.append(shows("col", occlusion=True))
        c, a = render(CELL, 48)
        mesh.materials[0] = shows("nrm")
        s, _ = render(CELL, 16)
        bpy.data.objects.remove(thing)
        y, x = (ROWS - 1 - i // COLUMNS) * CELL, i % COLUMNS * CELL
        colour[y:y + CELL, x:x + CELL] = np.dstack([to_srgb(bleed(c, a)), a])
        # Light passes through the blade but not through stems, which are the least green.
        through = np.clip((c[..., 1] / np.maximum(c[..., 0], 1e-3) - 0.9) * 1.6, 0, 1) * (a > 0.4)
        surface[y:y + CELL, x:x + CELL] = np.dstack([bleed(s, a), through])
    save(OUT / "Leaves.png", colour)
    save(OUT / "LeafSurface.png", surface)


# ------------------------------------------------------------------ bark
def smooth_noise(rng, size, fx, fy):
    """Repeating noise with about fx by fy features."""
    y, x = np.fft.fftfreq(size)[:, None] * size, np.fft.fftfreq(size)[None] * size
    keep = np.exp(-((x / fx) ** 2 + (y / fy) ** 2))
    n = np.fft.ifft2(np.fft.fft2(rng.standard_normal((size, size))) * keep).real
    return (n - n.mean()) / n.std()


def plates(rng, size, across, along, warp):
    """Distance to the cracks between bark plates, 0 in a crack."""
    v, u = np.mgrid[0:size, 0:size] / size
    u = u + smooth_noise(rng, size, 5, 5) * warp
    v = v + smooth_noise(rng, size, 5, 5) * warp
    points = rng.random((along, across, 2))
    cu, cv = np.floor(u * across).astype(int), np.floor(v * along).astype(int)
    best = np.full((2, size, size), 9.0)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            p = points[(cv + dy) % along, (cu + dx) % across]
            d = np.hypot(cu + dx + p[..., 0] - u * across, cv + dy + p[..., 1] - v * along)
            best = np.sort(np.concatenate([best, d[None]]), 0)[:2]
    return best[1] - best[0]


def bark(name, seed, across, along, crack, deep, face, moss):
    rng = np.random.default_rng(seed)
    size = 1024
    d = plates(rng, size, across, along, 0.016)
    fine = smooth_noise(rng, size, 150, 40) * 0.5 + smooth_noise(rng, size, 60, 12) * 0.5
    h = np.clip(d / crack, 0, 1) ** 0.6
    ridges = 1 - np.abs(smooth_noise(rng, size, 34, 5)) * 0.8
    h = np.clip(h * 0.4 + np.clip(ridges, 0, 1) * 0.38 + fine * 0.07 + smooth_noise(rng, size, 260, 200) * 0.025 + 0.12, 0, 1)
    tone = 1 + smooth_noise(rng, size, 6, 3) * 0.12 + fine * 0.08
    rgb = (np.asarray(deep) + (np.asarray(face) - np.asarray(deep)) * h[..., None] ** 1.3) * tone[..., None]
    green = np.clip(smooth_noise(rng, size, 5, 4) * 0.6 + smooth_noise(rng, size, 60, 60) * 0.35 - 0.35, 0, 1) * moss
    rgb = rgb + (np.array([0.10, 0.12, 0.035]) * (0.5 + h[..., None]) - rgb) * green[..., None]
    save(OUT / f"{name}.png", np.dstack([to_srgb(rgb), h]))


# ------------------------------------------------------------------ plants
class Branch:
    def __init__(self, points, radii, phase):
        self.points, self.radii, self.phase = np.asarray(points), np.asarray(radii), phase

    def at(self, t):
        x = t * (len(self.points) - 1)
        i = min(int(x), len(self.points) - 2)
        p = self.points[i] + (self.points[i + 1] - self.points[i]) * (x - i)
        r = self.radii[i] + (self.radii[i + 1] - self.radii[i]) * (x - i)
        return p, unit(self.points[i + 1] - self.points[i]), r


def grow(rng, start, direction, length, radius, steps, pull, wander, phase, end=0.25):
    """A branch that bends towards `pull` (up is positive) and wanders."""
    points, d = [np.asarray(start, float)], unit(direction)
    for i in range(steps):
        d = unit(d + UP * pull * (i + 1) / steps / steps * 4 + rng.normal(0, wander, 3))
        points.append(points[-1] + d * length / steps)
    return Branch(points, radius * (1 - (1 - end) * np.linspace(0, 1, steps + 1) ** 0.8), phase)


class Plant:
    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)
        self.levels = [[], [], []]
        # at, along, face, width, length, cell, phase
        self.cards = []

    def card(self, at, along, face, width, length, cell, phase):
        self.cards.append((np.asarray(at, float), unit(along), unit(face), width, length, cell, phase))


def tilted(turn, tilt):
    return np.array([math.cos(turn) * math.sin(tilt), math.sin(turn) * math.sin(tilt), math.cos(tilt)])


def broadleaf(seed, height):
    p = Plant(seed)
    r = p.rng
    trunk = grow(r, (0, 0, -0.4), (r.normal(0, 0.05), r.normal(0, 0.05), 1), height * 0.82, height * 0.024, 10, 0.2, 0.055, 0, 0.16)
    trunk.radii[0] *= 1.55
    trunk.radii[1] *= 1.08
    p.levels[0].append(trunk)
    turn = r.uniform(0, 6.28)
    mains = 17
    for i in range(mains):
        u = i / (mains - 1)
        at, _, rad = trunk.at(0.3 + 0.68 * u)
        turn += 2.4 + r.normal(0, 0.3)
        reach = height * 0.41 * math.sin(math.pi * (0.24 + 0.66 * u)) * r.uniform(0.8, 1.15)
        phase = r.random()
        main = grow(r, at, tilted(turn, 1.25 - 0.85 * u + r.normal(0, 0.1)), reach, rad * 0.5, 6, 0.22, 0.12, phase)
        p.levels[1].append(main)
        subs = max(4, int(reach * 1.7))
        for k in range(subs):
            s = 0.28 + 0.72 * (k + r.random() * 0.5) / subs
            q, along, rr = main.at(min(s, 0.99))
            side = unit(np.cross(along, UP)) * (1 if k % 2 else -1)
            d2 = along * 0.6 + side * r.uniform(0.6, 1.1) + UP * r.uniform(-0.1, 0.65)
            sub = grow(r, q, d2, reach * r.uniform(0.28, 0.46) * (1.15 - 0.4 * s), rr * 0.5, 4, 0.12, 0.16, phase)
            p.levels[2].append(sub)
            for c in range(6):
                e, along2, _ = sub.at(0.3 + 0.7 * (c + r.random() * 0.6) / 6)
                size = r.uniform(1.1, 1.6)
                p.card(e, along2 + r.normal(0, 0.55, 3) + UP * 0.1, UP * 0.9 + r.normal(0, 0.6, 3), size, size, int(r.random() < 0.4), phase)
        for c in range(4):
            e, along2, _ = main.at(0.5 + 0.5 * c / 3.01)
            size = r.uniform(0.95, 1.35)
            p.card(e, along2 + r.normal(0, 0.5, 3), UP + r.normal(0, 0.6, 3), size, size, int(r.random() < 0.4), phase)
    return p


def conifer(seed, height):
    p = Plant(seed)
    r = p.rng
    trunk = grow(r, (0, 0, -0.4), (0, 0, 1), height + 0.2, height * 0.019, 12, 0.1, 0.014, 0, 0.05)
    trunk.radii[0] *= 1.35
    p.levels[0].append(trunk)
    tiers = 25
    for i in range(tiers):
        u = i / (tiers - 1)
        at, _, rad = trunk.at(min(0.13 + 0.85 * u ** 0.92, 0.985))
        around = 6 if u < 0.7 else 5
        start = r.uniform(0, 6.28)
        for k in range(around):
            turn = start + k * 6.283 / around + r.normal(0, 0.16)
            reach = height * (0.225 * (1 - u) ** 0.8 + 0.02) * r.uniform(0.78, 1.12)
            phase = r.random()
            main = grow(r, at - UP * r.uniform(0, 0.3), tilted(turn, 1.72 - 0.75 * u + r.normal(0, 0.06)), reach,
                        max(rad * 0.28, 0.012), 4, 0.22, 0.04, phase, 0.2)
            p.levels[1 if reach > 1.2 else 2].append(main)
            sprays = max(2, int(reach * 2.5))
            for s in range(sprays):
                f = 0.12 + 0.88 * s / max(sprays - 1, 1)
                q, along, _ = main.at(min(f, 0.97))
                side = unit(np.cross(along, UP)) * (1 if s % 2 else -1)
                last = s == sprays - 1
                way = along if last else along * 0.75 + side * r.uniform(0.55, 0.95)
                length = (0.62 + reach * 0.16) * r.uniform(0.85, 1.2) * (1.0 if last else 1.1 - 0.25 * f)
                p.card(q, way - UP * 0.12 + r.normal(0, 0.06, 3), UP + r.normal(0, 0.22, 3), length * 0.95, length,
                       2 + int(r.random() < 0.5), phase)
    top, _, _ = trunk.at(0.95)
    for k in range(3):
        p.card(top, UP + r.normal(0, 0.1, 3), (math.cos(k * 2.1), math.sin(k * 2.1), 0.1), 0.6, 0.95, 2, 0.5)
    return p


def riverside(seed, height):
    """Hanging branches, as of a willow."""
    p = Plant(seed)
    r = p.rng
    trunk = grow(r, (0, 0, -0.4), (r.normal(0, 0.14), r.normal(0, 0.14), 1), height * 0.62, height * 0.036, 8, 0.1, 0.08, 0, 0.34)
    trunk.radii[0] *= 1.5
    p.levels[0].append(trunk)
    turn = r.uniform(0, 6.28)
    for i in range(13):
        at, _, rad = trunk.at(0.48 + 0.51 * i / 12)
        turn += 2.4 + r.normal(0, 0.3)
        phase = r.random()
        main = grow(r, at, tilted(turn, 0.95 - 0.55 * (i / 12) + r.normal(0, 0.1)), height * r.uniform(0.4, 0.54), rad * 0.45, 7, -0.62, 0.08, phase)
        p.levels[1].append(main)
        for k in range(11):
            q, along, rr = main.at(min(0.22 + 0.78 * k / 10, 0.98))
            out = unit(np.array([q[0], q[1], 0]) + r.normal(0, 0.5, 3))
            side = unit(np.cross(along, UP)) * (1 if k % 2 else -1)
            sub = grow(r, q, along * 0.5 + side * 0.8 + UP * 0.2, r.uniform(0.5, 1.2), rr * 0.4, 3, -0.5, 0.1, phase)
            p.levels[2].append(sub)
            for c in range(3):
                e, _, _ = sub.at(0.25 + 0.36 * c)
                length = min(r.uniform(1.3, 2.1), max(e[2] - 0.7, 0.7))
                p.card(e, -UP + out * 0.22 + r.normal(0, 0.12, 3), out + r.normal(0, 0.5, 3), length * 0.6, length,
                       4 + int(r.random() < 0.5), phase)
    return p


def bush(seed, height):
    p = Plant(seed)
    r = p.rng
    for i in range(9):
        d = tilted(i * 2.4 + r.normal(0, 0.3), r.uniform(0.15, 0.95))
        phase = r.random()
        main = grow(r, (d[0] * 0.1, d[1] * 0.1, -0.1), d, height * r.uniform(0.6, 0.9), 0.022, 4, 0.15, 0.14, phase)
        p.levels[1].append(main)
        for c in range(10):
            e, along, _ = main.at(0.25 + 0.72 * c / 9)
            size = r.uniform(0.42, 0.62) * height / 1.5
            p.card(e, along * 0.5 + r.normal(0, 0.6, 3) + UP * 0.15, UP * 0.7 + r.normal(0, 0.6, 3), size, size, 6, phase)
    return p


def fern(seed, size):
    p = Plant(seed)
    r = p.rng
    for i in range(13):
        d = tilted(i * 2.4 + r.normal(0, 0.2), 0.25 + 0.85 * i / 12 + r.normal(0, 0.06))
        length = size * r.uniform(0.8, 1.15)
        p.card((0, 0, -0.02), d, np.cross(np.cross(d, UP), d), length * 0.62, length, 7, r.random())
    return p


class Build:
    """One version of a plant as arrays of corners."""

    def __init__(self):
        self.v, self.n, self.uv, self.c, self.f, self.m = [], [], [], [], [], []

    def tube(self, branch, sides, rings, level):
        picks = np.unique(np.round(np.linspace(0, len(branch.points) - 1, rings)).astype(int))
        pts, rad = branch.points[picks], branch.radii[picks]
        first = len(self.v)
        # Whole turns of the bark, so it meets itself; a turn is about 0.9 m wide.
        turns = max(1, round(rad[0] * 6.283 / 0.9))
        along = 0
        side = unit(np.cross(pts[1] - pts[0], (0.3, 1, 0.1)))
        for i in range(len(pts)):
            d = unit(pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)])
            side = unit(side - d * np.dot(side, d))
            other = np.cross(d, side)
            if i:
                along += np.linalg.norm(pts[i] - pts[i - 1])
            for k in range(sides + 1):
                a = k / sides * 2 * math.pi
                n = side * math.cos(a) + other * math.sin(a)
                self.v.append(pts[i] + n * rad[i])
                self.n.append(n)
                self.uv.append((k / sides * turns, along / 1.8))
                self.c.append((0.55 if level else 0.8, branch.phase, i / (len(pts) - 1) * (0, 0.15, 0.3)[level], 0))
        for i in range(len(pts) - 1):
            for k in range(sides):
                a = first + i * (sides + 1) + k
                self.f.append((a, a + 1, a + sides + 2, a + sides + 1))
                self.m.append(0)

    def card(self, card, scale, rows, middle, spread, number, flat):
        at, along, face, width, length, cell, phase = card
        side = unit(np.cross(along, face))
        face = np.cross(side, along)
        width, length = width * scale, length * scale
        first = len(self.v)
        x0, y0 = cell % COLUMNS / COLUMNS, 1 - (cell // COLUMNS + 1) / ROWS
        for i in range(rows):
            t = i / (rows - 1)
            for s in (0, 1):
                p = at + along * length * t + side * width * (s - 0.5) - face * length * 0.22 * t * t
                out = (p - middle) / spread
                towards = face if np.dot(face, out) > 0 or flat > 0.6 else -face
                self.v.append(p)
                self.n.append(unit(unit(out) * (1 - flat) + towards * flat + UP * 0.12))
                inset = 0.004
                self.uv.append((x0 + (inset + s * (1 - 2 * inset)) / COLUMNS, y0 + (inset + t * (1 - 2 * inset)) / ROWS))
                self.c.append((float(np.clip((np.linalg.norm(out) - 0.25) / 0.75, 0, 1)), phase, 0.35 + 0.65 * t, number))
        for i in range(rows - 1):
            a = first + i * 2
            self.f.append((a, a + 1, a + 3, a + 2))
            self.m.append(1)

    def object(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([tuple(map(float, p)) for p in self.v], [], self.f)
        corners = np.array([i for f in self.f for i in f])
        n = np.asarray(self.n, np.float32)
        mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", np.asarray(self.uv, np.float32)[corners].ravel())
        mesh.color_attributes.new("Col", "FLOAT_COLOR", "CORNER").data.foreach_set("color", np.asarray(self.c, np.float32)[corners].ravel())
        mesh.attributes.new("nrm", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", (n * 0.5 + 0.5).ravel())
        for slot in ("Bark", "Leaves"):
            mesh.materials.append(bpy.data.materials.get(slot) or bpy.data.materials.new(slot))
        mesh.polygons.foreach_set("material_index", self.m)
        mesh.shade_smooth()
        mesh.normals_split_custom_set([tuple(map(float, x)) for x in n[corners]])
        thing = bpy.data.objects.new(name, mesh)
        scene.collection.objects.link(thing)
        return thing


# Sides and rings of the stems by level, share of the twigs kept, rows of a twig's card.
TREE = [
    dict(tubes=[(10, 11), (6, 7), (4, 4)], keep=1.0, rows=3),
    dict(tubes=[(6, 6), (3, 3), None], keep=0.36, rows=2),
    dict(tubes=[(3, 3), None, None], keep=0.1, rows=2),
]
SMALL = [dict(tubes=[None, (4, 4), None], keep=1.0, rows=3), dict(tubes=[None, None, None], keep=0.4, rows=2)]
FLAT = [dict(tubes=[None] * 3, keep=1.0, rows=4), dict(tubes=[None] * 3, keep=0.6, rows=2)]

# Name, how it grows, its versions, its bark, how much its twigs keep their own facing.
PLANTS = [
    ("Broadleaf_A", lambda: broadleaf(11, 13.5), TREE, "BarkBroad", 0.3),
    ("Broadleaf_B", lambda: broadleaf(29, 11.0), TREE, "BarkBroad", 0.3),
    ("Conifer_A", lambda: conifer(17, 16.0), TREE, "BarkConifer", 0.45),
    ("Conifer_B", lambda: conifer(23, 12.5), TREE, "BarkConifer", 0.45),
    ("Riverside_A", lambda: riverside(31, 9.5), TREE, "BarkBroad", 0.3),
    ("Riverside_B", lambda: riverside(41, 7.8), TREE, "BarkBroad", 0.3),
    ("Bush_A", lambda: bush(51, 1.7), SMALL, "BarkBroad", 0.3),
    ("Bush_B", lambda: bush(57, 1.2), SMALL, "BarkBroad", 0.3),
    ("Fern", lambda: fern(61, 0.85), FLAT, "BarkBroad", 0.5),
]


def build_plants():
    made = {}
    for name, grow_it, versions, _, flat in PLANTS:
        plant = grow_it()
        ends = np.array([c[0] + c[1] * c[4] * 0.5 for c in plant.cards])
        middle = (ends.min(0) + ends.max(0)) / 2
        spread = np.maximum((ends.max(0) - ends.min(0)) / 2, 0.1)
        order = plant.rng.permutation(len(plant.cards))
        numbers = plant.rng.random(len(plant.cards))
        for v, how in enumerate(versions):
            b = Build()
            for level, shape in enumerate(how["tubes"]):
                if shape:
                    for branch in plant.levels[level]:
                        b.tube(branch, *shape, level)
            keep = order[: max(int(len(order) * how["keep"]), 4)]
            for i in keep:
                b.card(plant.cards[i], how["keep"] ** -0.42, how["rows"], middle, spread, numbers[i], flat)
            made[f"{name}_{v}"] = b.object(f"{name}_{v}")
            print(f"{name}_{v}: {sum(len(f) - 2 for f in b.f)} triangles, {len(b.v)} corners, {len(keep)} twigs")
    return made


def export(things):
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.select_set(True)
    MODELS.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.fbx(
        filepath=str(MODELS / "Vegetation.fbx"), use_selection=True, object_types={"MESH"}, use_mesh_modifiers=False,
        mesh_smooth_type="OFF", colors_type="LINEAR", bake_space_transform=True, axis_forward="-Z", axis_up="Y",
        apply_scale_options="FBX_SCALE_UNITS", bake_anim=False, add_leaf_bones=False, path_mode="STRIP")


# ------------------------------------------------------------------ far pictures
FRAME, SIDES, HEIGHTS = 256, 4, (0, 25, 50, 80)


def far_material(picture, shows_what):
    """Emits colour, outward normal or "is a leaf", cut to the twigs' shape."""
    material = bpy.data.materials.new("far")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    leaf = picture == "Leaves"
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(str(OUT / f"{picture}.png"), check_existing=True)
    tex.image.colorspace_settings.name = "sRGB"
    tex.image.alpha_mode = "CHANNEL_PACKED"
    emit = nodes.new("ShaderNodeEmission")
    out = nodes.new("ShaderNodeOutputMaterial")
    if shows_what == "colour":
        # Deep twigs get little sky.
        colour = nodes.new("ShaderNodeVertexColor")
        colour.layer_name = "Col"
        split = nodes.new("ShaderNodeSeparateColor")
        links.new(colour.outputs["Color"], split.inputs["Color"])
        ramp = nodes.new("ShaderNodeMapRange")
        ramp.inputs["To Min"].default_value = 0.4
        links.new(split.outputs["Red"], ramp.inputs["Value"])
        scale = nodes.new("ShaderNodeVectorMath")
        scale.operation = "SCALE"
        links.new(tex.outputs["Color"], scale.inputs[0])
        links.new(ramp.outputs["Result"], scale.inputs["Scale"])
        links.new(scale.outputs["Vector"], emit.inputs["Color"])
    elif shows_what == "normal":
        read = nodes.new("ShaderNodeAttribute")
        read.attribute_name = "nrm"
        links.new(read.outputs["Color"], emit.inputs["Color"])
    else:
        emit.inputs["Color"].default_value = (1, 1, 1, 1) if leaf else (0, 0, 0, 1)
    if leaf:
        cut = nodes.new("ShaderNodeMath")
        cut.operation = "GREATER_THAN"
        cut.inputs[1].default_value = 0.4
        links.new(tex.outputs["Alpha"], cut.inputs[0])
        clear = nodes.new("ShaderNodeBsdfTransparent")
        mix = nodes.new("ShaderNodeMixShader")
        links.new(cut.outputs["Value"], mix.inputs[0])
        links.new(clear.outputs["BSDF"], mix.inputs[1])
        links.new(emit.outputs["Emission"], mix.inputs[2])
        links.new(mix.outputs["Shader"], out.inputs["Surface"])
    else:
        links.new(emit.outputs["Emission"], out.inputs["Surface"])
    return material


def far_sheets(made):
    plants = [p for p in PLANTS if p[0] != "Fern"]
    block = FRAME * SIDES
    colour, normal = (np.zeros((block * 2, block * 4, 4), np.float32) for _ in range(2))
    cam = camera()
    places = []
    for thing in made.values():
        thing.hide_render = True
    for i, (name, _, _, bark_name, _) in enumerate(plants):
        thing = made[f"{name}_0"]
        thing.hide_render = False
        v = np.array([p.co[:] for p in thing.data.vertices])
        v = v[v[:, 2] > 0]
        middle = v[:, 2].max() / 2
        size = 2.04 * np.linalg.norm(v - (0, 0, middle), axis=1).max()
        places.append(dict(name=name, middle=round(float(middle), 4), size=round(float(size), 4)))
        cam.data.ortho_scale = size
        y0, x0 = (1 - i // 4) * block, i % 4 * block
        looks = {}
        for what, samples in (("colour", 24), ("normal", 12), ("leaf", 12)):
            for slot, picture in enumerate((bark_name, "Leaves")):
                thing.data.materials[slot] = far_material(picture, what)
            for h, pitch in enumerate(HEIGHTS):
                for side in range(SIDES):
                    # From the south, then round by the east.
                    turn, up = side * math.pi / 2, math.radians(pitch)
                    way = Vector((math.sin(turn) * math.cos(up), -math.cos(turn) * math.cos(up), math.sin(up)))
                    cam.matrix_world = Matrix.Translation(Vector((0, 0, middle)) + way * 100) @ way.to_track_quat("Z", "Y").to_matrix().to_4x4()
                    looks[what, h, side] = render(FRAME, samples)
        for h in range(len(HEIGHTS)):
            for side in range(SIDES):
                c, a = looks["colour", h, side]
                n, _ = looks["normal", h, side]
                leaf, _ = looks["leaf", h, side]
                y, x = y0 + h * FRAME, x0 + side * FRAME
                colour[y:y + FRAME, x:x + FRAME] = np.dstack([to_srgb(bleed(c, a)), a])
                normal[y:y + FRAME, x:x + FRAME] = np.dstack([bleed(n, a), bleed(leaf, a)[..., 0]])
        thing.hide_render = True
        print("far", name, places[-1])
    save(OUT / "Far.png", colour)
    save(OUT / "FarNormal.png", normal)
    (OUT / "Far.json").write_text(json.dumps(places, indent=1) + "\n", newline="\n")


for thing in list(bpy.data.objects):
    bpy.data.objects.remove(thing)
OUT.mkdir(parents=True, exist_ok=True)
twig_sheets()
bark("BarkBroad", 3, 13, 3, 0.5, (0.035, 0.026, 0.02), (0.20, 0.155, 0.115), 0.55)
bark("BarkConifer", 9, 11, 8, 0.4, (0.03, 0.018, 0.012), (0.235, 0.135, 0.085), 0.2)
plants = build_plants()
export(plants.values())
if not QUICK:
    far_sheets(plants)
