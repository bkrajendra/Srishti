"""How a skirt or loincloth falls in each clip.

In each pose it begins where the skin beneath it would take it, over the thighs of those who sit. From there its weight
pulls it down until it lies on the legs or the ground. That is worked out here on the grid of points it was made from (ring_cloth in build.py), and then handed to eight bones around the waist, which
all that the client needs to move it are. They are children of the pelvis: cloth_0 in front, then around to the left.
"""
import numpy as np

AROUND, BONES = 28, 8
NAMES = [f"cloth_{k}" for k in range(BONES)]
GAP = 0.011


def shares(rows):
    """For each point of the grid how much it goes with each bone; the rest goes with the hips."""
    r, a = np.divmod(np.arange((rows + 1) * AROUND), AROUND)
    t = np.clip((r / rows) / 0.4, 0, 1)
    down = t * t * (3 - 2 * t)
    far = (a / AROUND * BONES)[:, None] - np.arange(BONES)
    far = np.abs((far + BONES / 2) % BONES - BONES / 2)
    return down[:, None] * np.clip(1 - far, 0, 1)


def balls(body, at, heads):
    """Hips and legs as rows of balls: whatever gets into one is pushed out the right way, however deep it is.
    Gives the bone of each, its middle at rest and its size."""
    made = []
    for s, way in (("l", 1), ("r", -1)):
        for upper, lower, first in (("thigh", "calf", 0.0), ("calf", "foot", 0.0)):
            a, b = heads[at[f"{upper}_{s}"]], heads[at[f"{lower}_{s}"]]
            long = np.linalg.norm(b - a)
            axis = (b - a) / long
            own = body.points[(body.points[:, 0] * way > 0.005)]
            t = (own - a) @ axis / long
            round_ = []
            for c in np.linspace(0.22 if upper == "thigh" else 0.05, 0.97, 13):
                near = own[(np.abs(t - c) < 0.07)]
                near = near[np.linalg.norm(np.cross(near - a, axis), axis=-1) < 0.14]
                if len(near) < 4:
                    continue
                off = (near - a) - ((near - a) @ axis)[:, None] * axis
                middle = (off.max(0) + off.min(0)) / 2
                round_.append((c, middle, np.linalg.norm(off - middle, axis=-1).mean()))
            if upper == "thigh":
                # Where it meets the hips it is as it is a little below.
                round_ = [(c, round_[0][1], round_[0][2]) for c in (0.0, 0.07, 0.14)] + round_
            made += [(at[f"{upper}_{s}"], a + axis * long * c + middle, size) for c, middle, size in round_]
    trunk = body.points
    for z in np.arange(heads[at["thigh_l"]][2] - 0.03, heads[at["spine_01"]][2] + 0.05, 0.03):
        near = trunk[np.abs(trunk[:, 2] - z) < 0.02]
        if len(near) < 6:
            continue
        wide, deep, y = np.abs(near[:, 0]).max(), np.ptp(near[:, 1]) / 2, (near[:, 1].max() + near[:, 1].min()) / 2
        deep = min(deep, wide)
        made += [(at["pelvis"], np.array([(wide - deep) * k, y, z]), deep) for k in (-1, -0.5, 0, 0.5, 1)]
    return np.array([m[0] for m in made]), np.array([m[1] for m in made]), np.array([m[2] for m in made])


class Cloth:
    def __init__(self, points, outer, body, hang, at, heads):
        """points: the grid at rest, row by row from the waist; outer: the same on its outside; body: the surface of hips and legs;
        hang: the grid as a Skin that goes with them."""
        self.hang = hang
        self.bones, self.middles, self.sizes = balls(body, at, heads)
        self.middles = self.middles - heads[self.bones]
        # What hangs before a thigh stays on that side of it, however high it is lifted.
        self.before = []
        for s, way in (("l", 1), ("r", -1)):
            bone = at[f"thigh_{s}"]
            axis = heads[at[f"calf_{s}"]] - heads[bone]
            axis = axis / np.linalg.norm(axis)
            front = np.array([0, -1.0, 0]) - axis * -axis[1]
            front /= np.linalg.norm(front)
            off = points - heads[bone]
            aside = off @ np.cross(front, axis)
            mine = np.flatnonzero((off @ front > 0) & (np.abs(aside) < 0.085) & (points[:, 0] * way > 0.02))
            self.before.append((bone, axis, front, mine, np.flatnonzero(self.bones == bone)))
        self.rest, self.outer, self.body = points, outer, body
        self.rows = len(points) // AROUND - 1
        self.w = shares(self.rows)
        grid = np.arange(len(points)).reshape(self.rows + 1, AROUND)
        links = []
        for dr, da, stiff in ((0, 1, 0.5), (1, 0, 0.9), (1, 1, 0.25), (1, -1, 0.25), (2, 0, 0.25), (0, 2, 0.15)):
            a, b = grid[:self.rows + 1 - dr], np.roll(grid, -da, 1)[dr:]
            links.append((a.ravel(), b.ravel(), np.linalg.norm(points[a.ravel()] - points[b.ravel()], axis=-1), stiff))
        self.links = links
        self.count = np.maximum(sum(np.bincount(np.concatenate(l[:2]), minlength=len(points)) * 0.5 for l in links), 1)[:, None]
        # Hide keeps some of its shape, most near the belt.
        r = np.arange(len(points)) // AROUND / self.rows
        self.keep = (0.12 * (1 - r) ** 2 + 0.02)[:, None]
        self.free = (r > 0)[:, None]

    def solid(self, turns, heads):
        return np.einsum("bij,bj->bi", turns[self.bones], self.middles) + heads[self.bones]

    def lay_on(self, x, turns, solid):
        """Brings what hangs before the thighs back to their front."""
        for bone, axis, front, mine, own in self.before:
            axis, front = turns[bone] @ axis, turns[bone] @ front
            side = np.cross(front, axis)
            along = (x[mine][:, None] - solid[own][None]) @ axis
            near = np.abs(along).argmin(1)
            off = x[mine] - solid[own][near]
            size = self.sizes[own][near] + GAP
            aside = np.minimum(np.abs(off @ side) / size, 1)
            beyond = np.abs(along[np.arange(len(mine)), near]) < 0.05
            lift = np.maximum(size * np.sqrt(1 - aside ** 2) - off @ front, 0) * beyond
            x[mine] += self.free[mine] * front * lift[:, None]
        return x

    def settle(self, x, shape, turns, solid, body, normals, rounds):
        x = self.lay_on(x.copy(), turns, solid)
        for n in range(rounds):
            x = x + self.free * (self.keep * (shape - x) + (0, 0, -0.0022))
            push = np.zeros_like(x)
            for a, b, long, stiff in self.links:
                way = x[b] - x[a]
                size = np.linalg.norm(way, axis=-1)
                # It folds more easily than it stretches.
                off = (size - long) / np.maximum(size, 1e-6) * np.where(size > long, stiff, stiff * 0.25)
                move = way * off[:, None] * 0.5
                for k in range(3):
                    push[:, k] += np.bincount(a, move[:, k], len(x)) - np.bincount(b, move[:, k], len(x))
            x = x + self.free * push / self.count * 1.6
            x = self.lay_on(x, turns, solid)
            for _ in range(2):
                away = x[:, None] - solid[None]
                far = np.linalg.norm(away, axis=-1)
                deep = self.sizes + GAP - far
                worst = deep.argmax(1)
                rows = np.arange(len(x))
                x = x + self.free * (away[rows, worst] / np.maximum(far[rows, worst], 1e-6)[:, None]) * np.maximum(deep[rows, worst], 0)[:, None]
            x[:, 2] = np.maximum(x[:, 2], 0.006)
            if n >= rounds - 2:
                away = x[:, None] - body[None]
                near = np.einsum("vbi,vbi->vb", away, away)
                best = np.argpartition(near, 3, axis=1)[:, :3]
                rows = np.arange(len(x))[:, None]
                weight = 1 / (near[rows, best] + 1e-5)
                weight /= weight.sum(1, keepdims=True)
                normal = np.einsum("vk,vki->vi", weight, normals[best])
                normal /= np.linalg.norm(normal, axis=-1, keepdims=True) + 1e-9
                over = np.einsum("vk,vki,vi->v", weight, away[rows, best], normal)
                inside = (over < GAP) & (over > -0.02) & (near.min(1) < 0.04 ** 2)
                x = x + self.free * normal * np.where(inside, GAP - over, 0)[:, None]
                x[:, 2] = np.maximum(x[:, 2], 0.006)
        return x

    def drape(self, turns, heads, pelvis, rest_heads):
        """Where the grid is in every frame of a loop, and where it would be if it only went with the hips."""
        frames = len(turns)
        shape = np.einsum("fij,vj->fvi", turns[:, pelvis], self.rest - rest_heads[pelvis]) + heads[:, pelvis][:, None]
        # A slow clip needs few poses; between them the cloth goes along with the hips.
        every = max(1, round(frames / 40))
        poses = np.unique(np.append(np.arange(0, frames, every), frames - 1))
        body, normals = self.body.posed(turns[poses], heads[poses], True)
        begin = self.hang.posed(turns[poses], heads[poses])
        own = np.zeros_like(begin)
        for i, f in enumerate(poses):
            x = self.settle(begin[i], begin[i], turns[f], self.solid(turns[f], heads[f]), body[i], normals[i], 28)
            own[i] = np.einsum("ji,vj->vi", turns[f, pelvis], x - heads[f, pelvis])
        t = np.arange(frames)
        i = np.clip(np.searchsorted(poses, t, "right") - 1, 0, len(poses) - 2)
        part = ((t - poses[i]) / (poses[i + 1] - poses[i]))[:, None, None]
        out = np.einsum("fij,fvj->fvi", turns[:, pelvis], own[i] * (1 - part) + own[i + 1] * part) + heads[:, pelvis][:, None]
        return out, shape

    def fit(self, out, shape, turns_pelvis):
        """The turn and place of each bone that bring the cloth closest to that."""
        frames, w = len(out), self.w
        thick = np.concatenate([self.rest, self.outer])
        # Its outer side, from how the grid faces.
        g = out.reshape(frames, self.rows + 1, AROUND, 3)
        across = np.roll(g, -1, 2) - np.roll(g, 1, 2)
        down = np.gradient(g, axis=1)
        face = np.cross(down, across)
        face /= np.linalg.norm(face, axis=-1, keepdims=True) + 1e-9
        sign = np.sign(np.sum(face[0, 0] * (g[0, 0] - g[0, 0].mean(0))))
        lift = np.linalg.norm(self.outer - self.rest, axis=-1).mean()
        target = np.concatenate([out, out + sign * face.reshape(frames, -1, 3) * lift * 3], 1)
        source = np.concatenate([self.rest, self.rest + (self.outer - self.rest) * 3])
        w2 = np.concatenate([w, w])
        rigid = np.concatenate([shape, shape + np.einsum("fij,vj->fvi", turns_pelvis, (self.outer - self.rest) * 3)], 1)
        centres = np.array([(source * w2[:, k:k + 1]).sum(0) / w2[:, k].sum() for k in range(BONES)])
        R = np.repeat(turns_pelvis[:, None], BONES, 1)
        P = np.stack([np.einsum("fvi,v->fi", rigid, w2[:, k]) / w2[:, k].sum() for k in range(BONES)], 1)
        hips = 1 - w2.sum(1)
        # First each bone goes with its own piece of cloth; from the hips some would turn the wrong way around. Then all of them share.
        for sweep in range(8):
            for k in range(BONES):
                use = np.flatnonzero(w2[:, k] > 0.05)
                have = rigid[:, use] * hips[use][None, :, None]
                for j in range(BONES):
                    if j != k and w2[use, j].any():
                        have = have + w2[use, j][None, :, None] * (np.einsum("fij,vj->fvi", R[:, j], source[use] - centres[j]) + P[:, j][:, None])
                want = (target[:, use] - have) / w2[use, k][None, :, None] if sweep else target[:, use]
                m = w2[use, k] ** 2
                m = m / m.sum()
                a, b = source[use] - (source[use] * m[:, None]).sum(0), want - np.einsum("fvi,v->fi", want, m)[:, None]
                H = np.einsum("vi,v,fvj->fij", a, m, b)
                u, _, vt = np.linalg.svd(H)
                d = np.sign(np.linalg.det(np.einsum("fij,fjk->fik", u, vt)))
                fix = np.tile(np.eye(3), (frames, 1, 1))
                fix[:, 2, 2] = d
                R[:, k] = np.einsum("fji,fjk,flk->fil", vt, fix, u)
                P[:, k] = np.einsum("fvi,v->fi", want, m) - np.einsum("fij,j->fi", R[:, k], (source[use] * m[:, None]).sum(0) - centres[k])
        return R, P, centres
