"""The work of the first people, posed by rule rather than by hand: what a tool or load does comes first, and the
body is fitted to it, so that hands hold what they hold on a man and a woman alike.

Each action is a function in ACTIONS that returns a Pose. Positions are metres for someone of the model's height, with
the ground at z = 0, the front at -y and the left at +x. Times go from 0 to 1 over a loop. To add one: write its
function here, name it in HumanClips.All and choose it in HumanClips.Choose (Srishti.Core); see docs/human-actions.md.
"""
import math

import numpy as np

FPS = 30
FINGERS = ("index", "middle", "ring", "pinky")
SOCKETS = ("hold_r", "hold_l", "hold_head")
# How far each joint of the fingers bends more than at rest, in degrees, and the thumb.
GRIPS = {"haft": ((48, 62, 35), (30, 25)), "stone": ((22, 32, 25), (18, 12)), "flat": ((2, 4, 4), (-5, 0)), "loose": ((14, 22, 14), (6, 6)), "cup": ((20, 26, 18), (8, 10))}
# From the bones of the hand to what it holds.
DEEP = {"haft": 0.034, "stone": 0.030, "flat": 0.020, "loose": 0.02, "cup": 0.026}


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def about(axis, degrees):
    """Turns around one axis, or one for each frame, by as many angles."""
    a = np.radians(np.asarray(degrees, float).reshape(-1))
    axis = unit(axis).reshape(-1, 3)
    n = max(len(a), len(axis))
    a, axis = np.broadcast_to(a, (n,)), np.broadcast_to(axis, (n, 3))
    k = np.zeros((len(a), 3, 3))
    k[:, 0, 1], k[:, 0, 2], k[:, 1, 0], k[:, 1, 2], k[:, 2, 0], k[:, 2, 1] = -axis[:, 2], axis[:, 1], axis[:, 2], -axis[:, 0], -axis[:, 1], axis[:, 0]
    return np.eye(3) + np.sin(a)[:, None, None] * k + (1 - np.cos(a))[:, None, None] * (k @ k)


def frame(first, second):
    """Axes from a direction and one that is roughly across it."""
    x = unit(first)
    z = unit(np.cross(x, second))
    return np.stack([x, np.cross(z, x), z], -1)


def spin(turns, axis):
    """How far turns go around an axis, in degrees."""
    w = np.trace(turns, axis1=1, axis2=2)
    v = np.stack([turns[:, 2, 1] - turns[:, 1, 2], turns[:, 0, 2] - turns[:, 2, 0], turns[:, 1, 0] - turns[:, 0, 1]], -1)
    return np.degrees(2 * np.arctan2(np.sum(v * axis, -1), 1 + w))


def track(keys, frames):
    """Goes through keys (time, value) and around again, resting at every turning point."""
    times = np.array([k[0] for k in keys], float)
    values = np.array([np.atleast_1d(np.asarray(k[1], float)) for k in keys])
    t = np.linspace(0, 1, frames)
    if len(times) == 1:
        return np.repeat(values, frames, 0)
    T, V = np.concatenate([times[-2:] - 1, times, times[:2] + 1]), np.concatenate([values[-2:], values, values[:2]])
    h = np.diff(T)[:, None]
    d = np.diff(V, axis=0) / h
    m = np.zeros_like(V)
    a, b = d[:-1], d[1:]
    w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    same = a * b > 1e-12
    m[1:-1] = np.where(same, (w1 + w2) / (w1 / np.where(same, a, 1) + w2 / np.where(same, b, 1)), 0)
    i = np.clip(np.searchsorted(T, t, "right") - 1, 1, len(T) - 3)
    s = ((t - T[i]) / h[i, 0])[:, None]
    H = h[i]
    return (2 * s ** 3 - 3 * s ** 2 + 1) * V[i] + (s ** 3 - 2 * s ** 2 + s) * H * m[i] + (3 * s ** 2 - 2 * s ** 3) * V[i + 1] + (s ** 3 - s ** 2) * H * m[i + 1]


class Pose:
    def __init__(self, body, frames):
        self.b, self.frames = body, frames
        n = len(body.NAMES)
        self.turns = np.tile(np.eye(3), (frames, n, 1, 1))
        self.start = np.tile(body.HEADS[body.AT["pelvis"]], (frames, 1))
        self.holds = {}
        self.missed = {}
        self.short = {}

    @classmethod
    def after(cls, body, turns, start):
        """Begins with a clip that there is."""
        p = cls(body, len(turns))
        p.turns, p.start = turns.copy(), start.copy()
        return p

    def k(self, *keys):
        return track(keys, self.frames)

    def at(self, bone):
        return self.b.chain(self.turns, self.start)[:, self.b.AT[bone]]

    def turn(self, bone):
        return self.turns[:, self.b.AT[bone]]

    def torso(self, hips, bend, yaw, lean=0, hip_yaw=None, hip_tilt=None, look=0):
        """hips: how far the pelvis is from standing; bend forward, yaw to the left and lean to the left, in degrees, at the shoulders."""
        z = lambda v: np.broadcast_to(np.asarray(v, float).reshape(-1), (self.frames,)) if np.ndim(v) else np.full(self.frames, float(v))
        bend, yaw, lean = z(bend), z(yaw), z(lean)
        hip_yaw = yaw * 0.35 if hip_yaw is None else z(hip_yaw)
        hip_tilt = bend * 0.4 if hip_tilt is None else z(hip_tilt)
        self.start = self.b.HEADS[self.b.AT["pelvis"]] + hips
        for bone, share in (("pelvis", 0), ("spine_01", 0.3), ("spine_02", 0.6), ("spine_03", 1), ("clavicle_l", 1), ("clavicle_r", 1)):
            turn = about((0, 0, 1), hip_yaw + (yaw - hip_yaw) * share) @ about((1, 0, 0), hip_tilt + (bend - hip_tilt) * share) @ about((0, 1, 0), lean * share)
            self.turns[:, self.b.AT[bone]] = turn
        # The head keeps looking where the work is.
        look = z(look)
        for bone, share in (("neck_01", 0.5), ("head", 1)):
            self.turns[:, self.b.AT[bone]] = about((0, 0, 1), yaw * (1 - 0.7 * share)) @ about((1, 0, 0), bend + (look - bend) * share) @ about((0, 1, 0), lean * (1 - share))
        return self

    def limb(self, upper, lower, end, to, pole, hinge):
        b = self.b
        u, l, e = b.AT[upper], b.AT[lower], b.AT[end]
        a0, b0 = b.HEADS[l] - b.HEADS[u], b.HEADS[e] - b.HEADS[l]
        la, lb = np.linalg.norm(a0), np.linalg.norm(b0)
        heads = b.chain(self.turns, self.start)
        h = heads[:, u]
        way = to - h
        far = np.linalg.norm(way, axis=-1, keepdims=True)
        near = np.clip(far, abs(la - lb) + 0.02, (la + lb) * 0.995)
        self.short[end] = np.maximum(far - near, 0)
        self.missed[end] = max(self.missed.get(end, 0), float((far - near).max()))
        way = way / far
        pole = np.broadcast_to(pole, way.shape)
        pole = unit(pole - way * np.sum(pole * way, -1, keepdims=True))
        along = (la * la + near * near - lb * lb) / (2 * near)
        mid = h + way * along + pole * np.sqrt(np.maximum(la * la - along * along, 0))
        tip = h + way * near
        n = np.cross(pole, way)
        for i, rest, now in ((u, a0, mid - h), (l, b0, tip - mid)):
            self.turns[:, i] = frame(now, n) @ frame(rest, hinge).T
        return tip

    def feet(self, left, right, knees=((0.12, -1, 0), (-0.12, -1, 0))):
        """Each foot: the ball's place (x, y, height), then degrees that it points out to the left and that its heel is raised."""
        for s, foot, knee in zip("lr", (left, right), knees):
            b = self.b
            ball, ankle = b.HEADS[b.AT[f"ball_{s}"]], b.HEADS[b.AT[f"foot_{s}"]]
            foot = np.broadcast_to(np.asarray(foot, float), (self.frames, 5))
            flat = about((0, 0, 1), foot[:, 3])
            turn = flat @ about((1, 0, 0), foot[:, 4])
            at = foot[:, :3] + (0, 0, ball[2] - 0.004)
            to = at + turn @ (ankle - ball)
            self.limb(f"thigh_{s}", f"calf_{s}", f"foot_{s}", to, np.einsum("fij,j->fi", flat, np.asarray(knee, float)), (1, 0, 0))
            self.turns[:, b.AT[f"foot_{s}"]], self.turns[:, b.AT[f"ball_{s}"]] = turn, flat
        return self

    def hand(self, s, point, across=None, palm=None, grip="haft", elbow=None):
        """Brings a hand to a point. across: where its thumb side points, along a haft it holds; palm: where its palm faces, or else as the lower arm likes it. The elbow goes where it is asked to, or to a side of that when the wrist would have to wring."""
        elbow = np.asarray(elbow if elbow is not None else ((0.35, 0.30, -1) if s == "l" else (-0.35, 0.30, -1)), float)
        before, best = self.turns.copy(), None
        way = unit(np.broadcast_to(np.asarray(point, float), (self.frames, 3)) - self.at(f"upperarm_{s}"))
        for aside in (0, 20, -20, 40, -40, 60, -60, 80, -80):
            self.turns = before.copy()
            self.missed.pop(f"hand_{s}", None)
            bent, turned = self.lay_hand(s, point, across, palm, grip, np.einsum("fij,j->fi", about(way, aside), elbow))
            cost = np.maximum(0, np.abs(turned) - 70).max() + 1.5 * np.maximum(0, bent - 45).max() + 0.25 * abs(aside)
            if best is None or cost < best[0]:
                best = cost, self.turns, (round(float(bent.max())), round(float(np.abs(turned).max())), aside), self.missed[f"hand_{s}"], self.short[f"hand_{s}"]
        self.turns, self.missed[f"hand_{s}"], self.short[f"hand_{s}"] = best[1], best[3], best[4]
        self.wrists = {**getattr(self, "wrists", {}), s: best[2]}
        return self

    def lay_hand(self, s, point, across, palm, grip, elbow):
        b = self.b
        hand = b.AT[f"hand_{s}"]
        rest, side, held = b.PALMS[s]
        point = np.broadcast_to(np.asarray(point, float), (self.frames, 3))
        # Shoulders go along when arms reach high.
        high = np.clip((point[:, 2] - self.at(f"upperarm_{s}")[:, 2]) / 0.45, 0, 1)
        clav = b.AT[f"clavicle_{s}"]
        self.turns[:, clav] = about((0, -1 if s == "l" else 1, 0), high * 20) @ self.turns[:, clav]
        across = None if across is None else unit(np.broadcast_to(np.asarray(across, float), (self.frames, 3)))
        palm = None if palm is None else unit(np.broadcast_to(np.asarray(palm, float), (self.frames, 3)))
        offset = held + rest[:, 2] * DEEP[grip] - b.HEADS[hand]
        wrist = point.copy()
        for _ in range(5):
            self.missed.pop(f"hand_{s}", None)
            self.limb(f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}", wrist, elbow, b.ELBOW[s])
            heads = b.chain(self.turns, self.start)
            arm = unit(heads[:, hand] - heads[:, b.AT[f"lowerarm_{s}"]])
            if across is None:
                along = unit(arm - palm * np.sum(arm * palm, -1, keepdims=True))
                thumb = np.cross(palm, along) * side
            elif palm is None:
                thumb = across
                along = unit(arm - thumb * np.sum(arm * thumb, -1, keepdims=True))
            else:
                thumb = unit(across - palm * np.sum(across * palm, -1, keepdims=True))
                along = np.cross(thumb, palm) * side
            facing = np.cross(along, thumb) * side
            turn = np.stack([along, thumb, facing], -1) @ rest.T
            wrist = point - np.einsum("fij,j->fi", turn, offset)
        self.turns[:, hand] = turn
        turned = self.twist(s)
        self.curl(s, grip)
        heads = b.chain(self.turns, self.start)
        arm = unit(heads[:, hand] - heads[:, b.AT[f"lowerarm_{s}"]])
        return np.degrees(np.arccos(np.clip(np.sum(arm * along, -1), -1, 1))), turned

    def twist(self, s):
        """The lower arm takes half of the wrist's turn, as real ones do."""
        b = self.b
        low, hand = b.AT[f"lowerarm_{s}"], b.AT[f"hand_{s}"]
        axis = unit(np.einsum("fij,j->fi", self.turns[:, low], b.HEADS[hand] - b.HEADS[low]))
        angle = spin(self.turns[:, hand] @ self.turns[:, low].transpose(0, 2, 1), axis)
        angle = (angle + 180) % 360 - 180
        self.turns[:, low] = about(axis, angle * 0.55) @ self.turns[:, low]
        return angle

    def curl(self, s, grip):
        b = self.b
        rest, side, _ = b.PALMS[s]
        bends, thumbs = GRIPS[grip]
        hand = self.turns[:, b.AT[f"hand_{s}"]]
        # Around the knuckles' line, so that the fingers go to the palm.
        axis = np.cross(rest[:, 0], rest[:, 2])
        for finger in FINGERS:
            total = 0
            for n, more in zip("123", bends):
                total += more
                self.turns[:, b.AT[f"{finger}_0{n}_{s}"]] = hand @ about(axis, total)[0]
        under = about(np.cross(rest[:, 1], rest[:, 2]), -thumbs[0])[0]
        for n, more in zip("123", (0, thumbs[1], thumbs[1] * 2)):
            self.turns[:, b.AT[f"thumb_0{n}_{s}"]] = hand @ under @ about(axis, more)[0]

    def hold(self, socket, at, turn=None, size=1.0):
        turn = np.tile(np.eye(3), (self.frames, 1, 1)) if turn is None else np.broadcast_to(turn, (self.frames, 3, 3))
        self.holds[socket] = np.broadcast_to(at, (self.frames, 3)), turn, np.broadcast_to(np.asarray(size, float).reshape(-1), (self.frames,))
        return self

    def in_palm(self, s):
        """Where a tool sits that this hand holds, whatever the arm does: haft to the thumb, edge away from the palm's heel."""
        b = self.b
        rest, side, held = b.PALMS[s]
        hand = b.AT[f"hand_{s}"]
        turn = self.turns[:, hand] @ rest
        at = b.chain(self.turns, self.start)[:, hand] + np.einsum("fij,j->fi", self.turns[:, hand], held + rest[:, 2] * DEEP["haft"] - b.HEADS[hand])
        along, thumb = turn[..., 0], turn[..., 1]
        return at, np.stack([np.cross(-along, thumb), -along, thumb], -1)


def haft(way, edge):
    """A tool's turn from where its head points and where its edge faces."""
    z = unit(way)
    x = unit(np.cross(-np.asarray(edge, float), z))
    return np.stack([x, np.cross(z, x), z], -1)


# ---- Each action

def chop(b):
    """An axe swung with both hands from over the right shoulder into a trunk before the left foot."""
    p = Pose(b, 49)
    up, hit, stay = 0.46, 0.64, 0.76
    p.torso(p.k((0, (0.02, 0.0, -0.06)), (up, (-0.05, 0.06, -0.04)), (hit, (0.05, -0.06, -0.12)), (stay, (0.05, -0.06, -0.12))),
            p.k((0, 14), (up, 2), (hit, 26), (stay, 26)), p.k((0, -5), (up, -42), (hit, 20), (stay, 18)), p.k((0, 0), (up, -4), (hit, 2), (stay, 2)), look=p.k((0, 22), (up, 16), (hit, 26)))
    p.feet((0.17, -0.30, 0, 8, 0), np.column_stack([np.tile((-0.15, 0.05, 0, -28), (p.frames, 1)), p.k((0, 8), (up, 0), (hit, 24), (stay, 22))]))
    grip = p.k((0, (0.06, -0.40, 0.98)), (0.22, (-0.06, -0.38, 1.10)), (up, (-0.12, -0.20, 1.26)), (0.56, (-0.03, -0.36, 1.18)), (hit, (0.10, -0.41, 0.92)), (stay, (0.10, -0.41, 0.92)))
    way = unit(p.k((0, (-0.15, -0.75, 0.50)), (0.22, (-0.60, -0.35, 0.80)), (up, (-0.55, 0.50, 0.62)), (0.56, (-0.75, -0.45, 0.50)), (hit, (-0.12, -0.97, -0.18)), (stay, (-0.12, -0.97, -0.18))))
    edge = p.k((0, (0.75, -0.2, -0.5)), (0.22, (0.5, -0.5, -0.2)), (up, (0.35, -0.75, 0.5)), (0.56, (0.7, -0.6, -0.3)), (hit, (0.9, -0.05, -0.45)), (stay, (0.9, -0.05, -0.45)))
    p.hold("hold_r", grip, haft(way, edge))
    p.hand("l", grip, way, elbow=(0.6, 0.1, -0.8))
    p.hand("r", grip + way * 0.19, way, elbow=(-0.8, 0.25, -0.6))
    return p


def pick_up(b, further=0.0):
    """Bends the knees, takes a load from the ground with both hands, rises with it and sets it down on the right."""
    p = Pose(b, 127)
    take, rise, turned, put, off = 0.20, 0.42, 0.56, 0.74, 0.86
    hips = p.k((0, (0, 0, -0.01)), (take - 0.03, (0, 0.13, -0.50)), (take + 0.03, (0, 0.13, -0.50)), (rise, (0, 0.03, -0.03)), (turned, (-0.03, 0.02, -0.03)), (put, (-0.08, 0.10, -0.48)), (put + 0.04, (-0.08, 0.10, -0.48)), (0.96, (0, 0, -0.01)))
    hips = hips + further * np.array((0, -0.5, -1.0))
    bend = p.k((0, 6), (take - 0.03, 68), (take + 0.03, 68), (rise, 2), (turned, 2), (put, 66), (put + 0.04, 66), (0.96, 6))
    yaw = p.k((0, 0), (rise, 0), (turned, -22), (put, -38), (put + 0.04, -38), (0.96, 0))
    p.torso(hips, bend, yaw, hip_tilt=bend * 0.45, look=p.k((0, 24), (take, 50), (rise, 18), (turned, 22), (put, 48), (0.96, 24)))
    p.feet((0.17, -0.07, 0, 14, 0), np.column_stack([np.tile((-0.17, 0.0, 0, -22), (p.frames, 1)), p.k((0, 0), (take, 14), (rise, 0), (put, 10), (0.96, 0))]), ((0.35, -1, 0), (-0.35, -1, 0)))
    ground, pile = np.array((0.0, -0.40, 0.0)), np.array((-0.27, -0.41, 0.0))
    load = p.k((0, ground), (take + 0.03, ground), (0.31, (0, -0.38, 0.42)), (rise, (0, -0.29, 0.90)), (turned, (-0.11, -0.28, 0.88)), (0.65, (-0.22, -0.41, 0.45)), (put, pile), (0.955, pile), (0.975, ground), (0.999, ground))
    size = p.k((0, 1), (0.95, 1), (0.958, 0.01), (0.975, 0.01), (0.99, 1))
    p.hold("hold_r", load, about((0, 0, 1), yaw), np.clip(size[:, 0], 0.01, 1))
    side = np.einsum("fij,j->fi", about((0, 0, 1), yaw), np.array((1.0, 0, 0)))
    front = np.einsum("fij,j->fi", about((0, 0, 1), yaw), np.array((0.0, -1, 0)))
    # Before and after, the hands hang by the body.
    on = p.k((0, 0), (take - 0.04, 1), (put + 0.04, 1), (off + 0.08, 0))
    for s, way in (("l", 1), ("r", -1)):
        free = np.array((way * 0.30, -0.07, 0.80))
        there = load + side * way * 0.128 + (0, 0, 0.11)
        away = (side * way * 0.13 + front * 0.12) * np.sin(np.pi * on)
        palm = unit(-side * way + np.array((0, 0, 0.35)) * on)
        p.hand(s, free * (1 - on) + there * on + away, unit(front * 0.5 + np.array((0, 0, 1.0)) * on + front * (1 - on)), palm, "stone", (way * 0.9, 0.35, -0.6))
    # Those with shorter arms go down further. While the hands swing to the load and away it does not matter.
    short = np.maximum(p.short["hand_l"], p.short["hand_r"]) * (on > 0.97)
    if np.ndim(further) == 0 and short.max() > 0.002:
        wide = np.max([np.roll(short, k, 0) for k in range(-5, 6)], 0)
        return pick_up(b, np.mean([np.roll(wide, k, 0) for k in range(-5, 6)], 0) * 1.15)
    p.missed.update(hand_l=float(short.max()), hand_r=float(short.max()))
    return p


def carry(b, base, how):
    """A walk or a stand that there is, with a load."""
    p = Pose.after(b, *base)
    n, AT = p.frames, b.AT
    chest = p.turn("spine_03").copy()
    yaw = np.degrees(np.arctan2(chest[:, 1, 0], chest[:, 0, 0]))
    level = about((0, 0, 1), yaw * 0.6)
    if how == "head":
        # Back and neck stay straight under it.
        for bone, keep in (("spine_01", 0.6), ("spine_02", 0.5), ("spine_03", 0.4), ("neck_01", 0.15), ("head", 0.0)):
            p.turns[:, AT[bone]] = b.between(level, p.turn(bone), keep)
        top = p.at("head") + np.einsum("fij,j->fi", p.turn("head"), b.CROWN - b.HEADS[AT["head"]])
        p.hold("hold_head", top, level)
        for s, way in (("r", -1), ("l", 1)):
            out = np.einsum("fij,j->fi", level, np.array((way, 0.0, 0)))
            ahead = np.einsum("fij,j->fi", level, np.array((0.0, -1, 0)))
            p.hand(s, top + out * 0.128 + (0, 0, 0.075) + ahead * 0.02, None, -out, "flat", (way * 1.0, -0.35, -0.3))
    else:
        # Logs on the right shoulder, the head a little away from them.
        tilt = about((0, 1, 0), 7)[0]
        for bone, share in (("neck_01", 0.6), ("head", 1)):
            p.turns[:, AT[bone]] = p.turn(bone) @ about((0, 1, 0), 9 * share)[0]
        shoulder = p.at("spine_03") + np.einsum("fij,j->fi", chest, b.SHOULDER - b.HEADS[AT["spine_03"]])
        turn = level @ about((1, 0, 0), 8)[0]
        at = shoulder + np.einsum("fij,j->fi", turn, np.array((-0.02, -0.06, -0.012)))
        p.hold("hold_r", at, turn)
        front, out = np.einsum("fij,j->fi", turn, np.array((0.0, -1, 0))), np.einsum("fij,j->fi", turn, np.array((-1.0, 0, 0)))
        p.hand("r", at + front * 0.27 + out * 0.10 + (0, 0, 0.12), None, unit(-out + np.array((0, 0, -0.25))), "stone", (-0.75, -0.45, -0.9))
        p.twist("l")
    return p


def kneel(b, base, frames, bend, look):
    """On the knees and back on the heels, as in the clip for mourning, with the back as asked. Also gives the place over the lap where hands work."""
    p = Pose.after(b, *(x[:1].repeat(frames, 0) for x in base))
    hips = p.turn("pelvis")
    yaw = np.degrees(np.arctan2(hips[:, 1, 0], hips[:, 0, 0]))
    bend, look = np.broadcast_to(np.ravel(bend), (frames,)), np.broadcast_to(np.ravel(look), (frames,))
    for bone, share in (("spine_01", 0.35), ("spine_02", 0.65), ("spine_03", 1), ("clavicle_l", 1), ("clavicle_r", 1)):
        p.turns[:, b.AT[bone]] = about((0, 0, 1), yaw) @ about((1, 0, 0), bend * share)
    for bone, share in (("neck_01", 0.5), ("head", 1)):
        p.turns[:, b.AT[bone]] = about((0, 0, 1), yaw) @ about((1, 0, 0), bend + (look - bend) * share)
    hip, knee = (p.at("thigh_l") + p.at("thigh_r")) / 2, (p.at("calf_l") + p.at("calf_r")) / 2
    lap = hip + (knee - hip) * 0.98
    lap[:, 2] = np.maximum(hip, knee)[:, 2] + 0.21
    return p, lap


def knap(b, base):
    """The left hand turns a core over the lap, the right strikes it with a stone."""
    frames = 73
    hit = [(0, 0), (0.10, 1), (0.17, -0.06), (0.22, 0.25), (0.32, 1), (0.39, -0.06), (0.44, 0.25), (0.54, 1), (0.61, -0.06), (0.68, 0.5), (0.85, 0.35)]
    lift = track(hit, frames)
    # At every stroke the back gives a little.
    p, lap = kneel(b, base, frames, 20 - 4 * lift[:, 0], 42)
    give = np.where(lift < 0, 1, 0)
    work = lap + (0.03, 0, 0) + p.k((0, (0, 0, 0)), (0.66, (0, 0, 0)), (0.78, (0.0, 0.02, 0.06)), (0.92, (0, 0, 0))) - give * (0, 0, 0.006)
    turn = about((0, 0, 1), p.k((0, 0), (0.62, 0), (0.76, 35), (0.90, 0)))
    p.hold("hold_l", work, turn)
    p.hand("l", work + (0.035, 0.0, -0.038), None, unit(np.array((-0.45, 0, 1.0))), "cup", (0.9, 0.2, -0.5))
    strike = work + (-0.030, 0.0, 0.085) + lift * (-0.07, 0.03, 0.17)
    p.hold("hold_r", strike, about((0, 1, 0), 25 - 20 * lift[:, 0]))
    p.hand("r", strike + (-0.028, 0.0, 0.004), None, unit(np.array((1.0, 0, -0.35))), "stone", (-0.9, 0.2, -0.45))
    return p


def craft(b, base):
    """Works at something in the left hand with the fingers of the right, and turns it now and then."""
    frames = 121
    p, lap = kneel(b, base, frames, track([(0, 18), (0.5, 21), (0.8, 16)], frames), track([(0, 42), (0.8, 36)], frames))
    work = lap + (0.02, 0.0, 0.02) + p.k((0, (0, 0, 0)), (0.62, (0, 0, 0)), (0.76, (0.01, 0.03, 0.07)), (0.92, (0, 0, 0)))
    turn = about((0, 0, 1), p.k((0, 0), (0.60, 0), (0.75, 50), (0.95, 0)))
    p.hold("hold_l", work, turn)
    p.hand("l", work + (0.03, 0.0, -0.030), None, unit(np.array((-0.5, 0, 1.0))), "cup", (0.9, 0.2, -0.5))
    # Rubs and pulls, three times, then holds it up to look.
    pull = [(0, 0), (0.08, 1), (0.18, 0), (0.27, 1), (0.37, 0), (0.46, 1), (0.56, 0), (0.75, 0.3), (0.95, 0)]
    p.hand("r", work + (-0.055, 0.0, 0.035) + p.k(*pull) * (-0.09, -0.03, 0.03), None, unit(np.array((0.8, 0.1, -0.7))), "stone", (-0.9, 0.2, -0.45))
    return p


def seated(b, base):
    """At rest, hands on the thighs, looking up now and then."""
    frames = 121
    breath = np.sin(np.linspace(0, 2 * np.pi, frames))
    p, lap = kneel(b, base, frames, 4 + 1.2 * breath, track([(0, 10), (0.4, 4), (0.7, 14)], frames))
    for s, way in (("l", 1), ("r", -1)):
        hip, knee = p.at(f"thigh_{s}"), p.at(f"calf_{s}")
        p.hand(s, hip + (knee - hip) * 0.66 + (0, 0, 0.168), None, (-way * 0.1, 0, -1), "loose", (way * 0.9, 0.5, -0.4))
    return p


def dig(b):
    """Drives a stick into the soil with both hands, levers it back and throws the soil up."""
    p = Pose(b, 79)
    high, down, held, pried = 0.22, 0.36, 0.46, 0.70
    p.torso(p.k((0, (0, 0.05, -0.10)), (high, (0, 0.04, -0.06)), (down, (0, 0.06, -0.20)), (held, (0, 0.06, -0.20)), (pried, (0, 0.13, -0.17))),
            p.k((0, 30), (high, 22), (down, 44), (held, 44), (pried, 32)), p.k((0, -6), (high, -8), (down, -2), (pried, -8)), look=p.k((0, 42), (down, 48), (pried, 44)))
    p.feet((0.15, -0.22, 0, 10, 0), np.column_stack([np.tile((-0.17, 0.12, 0, -20), (p.frames, 1)), p.k((0, 18), (down, 26), (pried, 8))]))
    tip = p.k((0, (0.0, -0.60, 0.06)), (high, (0.0, -0.57, 0.20)), (down, (0.0, -0.60, -0.13)), (held, (0.0, -0.60, -0.13)), (pried, (0.0, -0.65, -0.02)), (0.84, (0.0, -0.64, 0.08)))
    way = unit(p.k((0, (0.02, 0.30, 1)), (high, (0.02, 0.22, 1)), (down, (0.02, 0.16, 1)), (held, (0.02, 0.16, 1)), (pried, (0.02, 0.34, 1)), (0.84, (0.02, 0.33, 1))))
    grip = tip + way * 0.78
    # Both hands above the grip that the model has, where a stick is held to drive it in.
    p.hold("hold_r", grip, haft(way, np.tile((0.0, -1, 0), (p.frames, 1))))
    p.hand("r", grip + way * 0.08, way, elbow=(-0.8, 0.5, -0.5))
    p.hand("l", grip + way * 0.27, way, elbow=(0.9, 0.3, -0.4))
    return p


def gather(b):
    """Picks from a bush with the right hand into the left."""
    p = Pose(b, 103)
    spots = ((-0.14, -0.48, 0.95), (0.02, -0.50, 0.82), (-0.22, -0.46, 0.80))
    times = (0.12, 0.45, 0.78)
    bowl_at = np.array((0.13, -0.30, 0.94))
    p.torso(p.k((0.12, (-0.02, 0.05, -0.05)), (0.28, (0.01, 0.03, -0.03)), (0.45, (0.0, 0.08, -0.12)), (0.61, (0.01, 0.03, -0.04)), (0.78, (-0.03, 0.08, -0.13)), (0.94, (0.01, 0.03, -0.03))),
            p.k((0.12, 20), (0.28, 14), (0.45, 32), (0.61, 16), (0.78, 33), (0.94, 14)), p.k((0.12, 8), (0.28, 2), (0.45, 16), (0.61, 2), (0.78, 4), (0.94, 2)), look=p.k((0.12, 26), (0.28, 34), (0.45, 38), (0.61, 34), (0.78, 38), (0.94, 34)))
    p.feet((0.13, -0.14, 0, 10, 0), (-0.14, 0.05, 0, -18, 6))
    keys, sway = [], p.k((0, (0, 0, 0)), (0.45, (0, 0.0, -0.05)), (0.61, (0, 0, 0)), (0.78, (0, 0, -0.05)), (0.94, (0, 0, 0)))
    for t, spot in zip(times, spots):
        # A short tug, then into the hand.
        keys += [(t - 0.02, spot), (t + 0.02, np.array(spot) + (0, -0.01, 0)), (t + 0.05, np.array(spot) + (0.0, 0.06, 0.02)), (t + 0.14, bowl_at + (-0.035, 0, 0.075)), (t + 0.18, bowl_at + (-0.035, 0, 0.07))]
    bowl = bowl_at + sway
    p.hand("l", bowl, None, (-0.15, 0.1, 1), "cup", (0.7, 0.6, -0.8))
    p.hold("hold_l", bowl + (0, 0, 0.004), about((0, 0, 1), 20))
    p.hand("r", p.k(*keys), (0.55, 0.1, 0.8), None, "stone", (-0.9, 0.35, -0.5))
    at, turn = p.in_palm("r")
    return p.hold("hold_r", at, turn)


def build(b):
    """Holds a pole upright with the left hand and drives it in with a stone."""
    p = Pose(b, 91)
    beats = [(0.0, 1), (0.10, 0), (0.15, 0.10), (0.30, 1), (0.40, 0), (0.45, 0.10), (0.60, 1), (0.70, 0), (0.75, 0.10), (0.88, 0.75)]
    lift = p.k(*beats)
    foot = np.array((0.02, -0.40, -0.10))
    p.torso((0, 0.02, -0.045) + (1 - lift) * (0, -0.005, -0.035), 10 + 9 * (1 - lift[:, 0]), -4 - 10 * lift[:, 0], look=22)
    p.feet((0.17, -0.12, 0, 12, 0), (-0.16, 0.08, 0, -24, 5))
    p.hold("hold_l", foot, about((0, 0, 1), 10))
    p.hand("l", foot + (0.012, 0.012, 1.01), (0, 0, 1), elbow=(0.8, 0.3, -0.6))
    top = foot + (0, 0, 1.22)
    strike = top + (0, 0, 0.045) + lift * (-0.07, 0.10, 0.24)
    p.hold("hold_r", strike, about((0, 1, 0), 80 - 30 * lift[:, 0]))
    p.hand("r", strike + (-0.012, 0.0, 0.030), None, unit(np.array((0.45, -0.1, -1.0))), "stone", (-0.8, 0.45, -0.55))
    return p


def sleeping(b, base):
    """As in the clip that there is, but with both hands at rest on the belly."""
    p = Pose.after(b, *base)
    breath = np.sin(np.linspace(0, 2 * np.pi, p.frames))[:, None]
    belly = p.at("spine_02")
    for s, way, up in (("l", 1, 0.05), ("r", -1, 0.13)):
        at = np.column_stack([belly[:, 0] + way * 0.05, belly[:, 1] + up, np.full(p.frames, b.BELLY + 0.022)])
        p.hand(s, at + breath * (0, 0, 0.002), None, (way * -0.12, 0, -1), "loose", (way, 0.15, -0.35))
    return p


# From clips of export_fbx.py: which of them an action begins with.
BASES = {"carry_wood": "walk_carry", "carry_wood_idle": "idle", "carry_head": "walk", "carry_head_idle": "idle", "knap": "mourn", "craft": "mourn", "seated_idle": "mourn", "sleeping": "sleeping"}
ACTIONS = {
    "chop": chop, "pick_up": pick_up, "dig": dig, "gather": gather, "build": build,
    "carry_wood": lambda b, base: carry(b, base, "wood"), "carry_wood_idle": lambda b, base: carry(b, base, "wood"),
    "carry_head": lambda b, base: carry(b, base, "head"), "carry_head_idle": lambda b, base: carry(b, base, "head"),
    "knap": knap, "craft": craft, "seated_idle": seated, "sleeping": sleeping,
}
# What to show in the preview; the client has its own table.
SHOWN = {"chop": {"hold_r": "StoneAxe"}, "pick_up": {"hold_r": "Stone"}, "dig": {"hold_r": "DiggingStick"}, "gather": {"hold_l": "Berries"}, "build": {"hold_r": "Hammerstone", "hold_l": "Pole"},
         "carry_wood": {"hold_r": "Logs"}, "carry_wood_idle": {"hold_r": "Logs"}, "carry_head": {"hold_head": "Stone"}, "carry_head_idle": {"hold_head": "Pot"},
         "knap": {"hold_r": "Hammerstone", "hold_l": "Core"}, "walk_carry": {"hold_r": "Bundle"}, "craft": {"hold_l": "Cord"}, "hunt_ready": {"hold_r": "StoneTool"}, "run": {"hold_r": "StoneTool"}, "walk": {"hold_r": "StoneAxe"}}
