"""Model the raccoon who comes for the bacon. visitors.py builds it into visitors.glb along with the hiker.

Each part is a bare form carved from blended ellipsoids, skinned by shooting rays at it, with fur laid over it in
overlapping clumps. Colour is painted by fur_fs from each part's own coordinates, so there are no textures.

Head space: z toward the nose, y up, x to its left, origin in the middle of the skull. Body space: the same, with
the origin on the ground between the feet. One unit is about 15 cm.
"""
import math

import numpy as np
from mathutils import Vector, noise

from campfire import TAU, grid_faces, mesh, node, smooth

EYE = (0.160, 0.030, 0.292)     # and mirrored; EYE in fur_fs
EYE_R = 0.093


# ---------------------------------------------------------------- forms

def ball(p, c, r):
    """Distance to an ellipsoid, near enough."""
    q = (p - np.array(c)) / np.array(r)
    k0 = np.linalg.norm(q, axis=-1)
    k1 = np.linalg.norm(q / np.array(r), axis=-1)
    return k0 * (k0 - 1) / np.maximum(k1, 1e-6)


def cone(p, a, b, ra, rb):
    a, b = np.array(a, float), np.array(b, float)
    ba = b - a
    h = np.clip(((p - a) @ ba) / (ba @ ba), 0, 1)
    return np.linalg.norm(p - a - h[..., None] * ba, axis=-1) - (ra + (rb - ra) * h)


def blend(*parts, k):
    out = parts[0]
    for d in parts[1:]:
        h = np.clip(0.5 + 0.5 * (d - out) / k, 0, 1)
        out = d + (out - d) * h - k * h * (1 - h)
    return out


def both(p):
    """Fold the left half onto the right."""
    return np.stack([np.abs(p[..., 0]), p[..., 1], p[..., 2]], axis=-1)


def skull(p):
    q = both(p)
    d = blend(
        ball(q, (0, 0.03, -0.07), (0.385, 0.320, 0.380)),
        ball(q, (0.235, -0.095, 0.00), (0.235, 0.210, 0.250)),       # cheeks
        cone(q, (0, -0.080, 0.20), (0, -0.115, 0.480), 0.195, 0.096),   # muzzle
        cone(q, (0, 0.060, 0.22), (0, -0.050, 0.500), 0.120, 0.068),    # bridge
        ball(q, (0.150, 0.150, 0.215), (0.125, 0.075, 0.110)),       # brow
        k=0.085,
    )
    d = blend(d, ball(q, (0.052, -0.138, 0.465), (0.068, 0.060, 0.082)), k=0.035)     # whisker pads
    d = blend(d, ball(q, (0, -0.208, 0.345), (0.084, 0.052, 0.130)), k=0.030)         # chin
    socket = np.linalg.norm(q - np.array(EYE), axis=-1) - (EYE_R + 0.016)
    h = np.clip(0.5 - 0.5 * (d + socket) / 0.030, 0, 1)
    return d + (-socket - d) * h + 0.030 * h * (1 - h)


def trunk(p):
    q = both(p)
    return blend(
        ball(q, (0, 0.62, -0.04), (0.560, 0.600, 0.500)),
        ball(q, (0, 1.17, 0.05), (0.420, 0.480, 0.370)),
        ball(q, (0.270, 1.30, 0.06), (0.190, 0.250, 0.210)),         # shoulders
        cone(q, (0, 1.40, 0.08), (0, 1.74, 0.16), 0.29, 0.25),          # neck
        ball(q, (0.340, 0.330, 0.13), (0.270, 0.340, 0.390)),        # haunches
        k=0.16,
    )


def cast(form, origin, rays, far=3.0):
    """Where rays running in toward the origin first meet the form."""
    t = np.full(rays.shape[:-1], far)
    for _ in range(90):
        t = np.maximum(t - 0.85 * form(origin + rays * t[..., None]), 0.0)
    return origin + rays * t[..., None]


def normals(form, p, e=3e-3):
    g = np.stack([form(p + e * np.eye(3)[k]) - form(p - e * np.eye(3)[k]) for k in range(3)], axis=-1)
    return g / np.maximum(np.linalg.norm(g, axis=-1, keepdims=True), 1e-9)


def hashed(i, j, s=0.0):
    return np.modf(np.abs(np.sin(i * 127.1 + j * 311.7 + s * 74.7) * 43758.5453))[0]


def clumps(along, around, n, m, seed=0.0):
    """Fur in overlapping tufts, each rising to a point. `along` runs with the lie of the fur, `around` wraps 0..1.
    Gives how far each point is raised, 0..1."""
    row = np.floor(along * n)
    best = np.zeros_like(along)
    for back in (0, 1):
        r = row - back
        x = around * m + 0.5 * np.mod(r, 2)
        col = np.floor(x)
        h = hashed(r, np.mod(col, m), seed)
        b = np.abs((x - col) * 2 - 1)
        length = 1.25 + 0.55 * h
        a = (along * n - r) / (length * (1.0 - 0.62 * b ** 1.3))
        best = np.maximum(best, np.where(a <= 1.0, np.clip(a, 0, 1) ** 1.25 * (1 - 0.75 * b ** 2.0) * (0.70 + 0.30 * h), 0))
    return best


def skin(name, mat, pts, uvs, caps=True):
    rows, seg = pts.shape[:2]
    faces = grid_faces(rows, seg)
    if caps:
        faces += [tuple(range(seg)), tuple(range((rows - 1) * seg, rows * seg))]
    return mesh(name, mat, [tuple(v) for v in pts.reshape(-1, 3).tolist()], faces, [tuple(v) for v in uvs.reshape(-1, 2).tolist()])


class Tufts:
    """Loose points of fur that break the outline."""

    def __init__(self):
        self.verts, self.faces, self.uvs = [], [], []

    def add(self, at, way, nrm, length, wide, curl=0.25, tag=0.0):
        way, nrm = Vector(way).normalized(), Vector(nrm).normalized()
        side = way.cross(nrm).normalized()
        nrm = side.cross(way).normalized()
        base, rows, seg = len(self.verts), 6, 8
        for j in range(rows):
            u = j / (rows - 1)
            w = wide * (1 - u) ** 0.70 * (0.80 + 0.9 * u * (1 - u)) + 0.0015
            mid = Vector(at) + way * (length * u) - nrm * (curl * length * u * u) - nrm * 0.02 * (1 - u)
            for i in range(seg):
                a = TAU * i / seg
                self.verts.append(tuple(mid + side * math.cos(a) * w + nrm * math.sin(a) * w * 0.34))
                self.uvs.append((tag, u))
        self.faces += [tuple(base + v for v in f) for f in grid_faces(rows, seg)]
        self.faces += [tuple(range(base, base + seg)), tuple(range(base + (rows - 1) * seg, base + rows * seg))]

    def build(self, name, mat):
        return mesh(name, mat, self.verts, self.faces, self.uvs)


# ---------------------------------------------------------------- the head

def head():
    """Skinned from the nose back, so there are most points where the face is."""
    rows, seg = 72, 96
    b = (np.arange(rows) + 0.35) / (rows - 0.3)
    b = math.pi * (0.62 * b + 0.38 * b ** 2.2)
    a = TAU * np.arange(seg) / seg
    B, A = np.meshgrid(b, a, indexing="ij")
    o = np.array([0.0, -0.045, 0.10])
    rays = np.stack([np.sin(B) * np.sin(A), np.sin(B) * np.cos(A), np.cos(B)], axis=-1)
    p = cast(skull, o, rays)
    n = normals(skull, p)
    # fur lies back from the nose; short on the muzzle, long at the cheeks and behind
    z, y, x = p[..., 2], p[..., 1], np.abs(p[..., 0])
    long_ = np.clip((0.30 - z) / 0.45, 0, 1) * 0.6 + np.clip((x - 0.24) / 0.14, 0, 1) * np.clip((0.10 - y) / 0.20, 0, 1) * 0.6
    eye = np.linalg.norm(both(p) - np.array(EYE), axis=-1)
    long_ *= np.clip((eye - EYE_R - 0.03) / 0.10, 0, 1)
    lift = clumps(np.clip((0.55 - z) / 1.05, 0, 1), A / TAU, 8, 20, 3.0)
    p = p + (n * 0.050 + np.array([0, 0, -0.045])) * (lift * long_)[..., None]
    return skin("RacHead", "M_FurHead", p, np.stack([B / math.pi, A / TAU], axis=-1))


def ruff():
    """The points of fur that make its cheeks so wide, a tuft on the crown, and wisps at the back of the jaw."""
    out = Tufts()

    def on(x, y, z):
        d = np.array([[x, y, z]], float) - np.array([0.0, -0.045, 0.0])
        d /= np.linalg.norm(d)
        p = cast(skull, np.array([0.0, -0.045, 0.0]), d)
        return p[0], normals(skull, p)[0]

    for s in (-1, 1):
        # three rows, each lying over the one behind it, longest below the ear and along the jaw
        for row, (z, reach, back) in enumerate(((-0.13, 1.06, -0.95), (-0.02, 1.0, -0.72), (0.085, 0.80, -0.55))):
            for k in range(8):
                a = 0.30 - 0.235 * k - 0.08 * row                 # round the side of the face, from the ear to the chin
                full = math.sin(math.pi * min(max((k + 1.0) / 8.6, 0), 1)) ** 0.7
                j = noise.noise(Vector((k * 1.7 + 3.1 * row, s * 2.0, 0.5)))
                p, n = on(s * math.cos(a), math.sin(a), z)
                way = Vector((s * math.cos(a - 0.30), math.sin(a - 0.30), back + 0.2 * j))
                out.add(p - n * 0.030, way, n, (0.155 + 0.115 * full) * reach * (1 + 0.35 * j), 0.074 + 0.020 * full, 0.10, 1.0)
    for x, z, length in ((-0.035, 0.05, 0.12), (0.030, 0.02, 0.15), (0.000, -0.06, 0.13), (0.085, -0.02, 0.09), (-0.09, -0.03, 0.10)):
        p, n = on(x, 0.40, z)
        out.add(p, (x * 3.0, 0.62, -0.80), n, length, 0.036, 0.35, 0.0)
    return out.build("RacHeadRuff", "M_FurHead")


def nose():
    rows, seg = 16, 24
    out, uv = np.zeros((rows, seg, 3)), np.zeros((rows, seg, 2))
    for j in range(rows):
        b = math.pi * (j + 0.05) / (rows - 0.9)
        for i in range(seg):
            a = TAU * i / seg
            x, y, z = math.sin(b) * math.sin(a), math.sin(b) * math.cos(a), math.cos(b)
            w = 1 + 0.22 * y                                     # broad on top, narrow below
            dent = 0.012 * math.exp(-(((abs(x) - 0.52) / 0.22) ** 2 + ((y + 0.05) / 0.30) ** 2)) * max(z, 0)
            split = 0.010 * math.exp(-((x / 0.10) ** 2)) * max(z, 0) * smooth(0.1, -0.5, y)
            out[j, i] = (0.074 * x * w, -0.062 + 0.050 * y, 0.556 + 0.052 * z - dent - split)
            uv[j, i] = (x, y)
    return skin("RacHeadNose", "M_FurNose", out, uv)


def eyes():
    rows, seg = 18, 28
    verts, uvs, faces = [], [], []
    for s in (-1, 1):
        # the ball faces a little outward
        out = Vector((s * 0.30, 0.03, 1.0)).normalized()
        x = Vector((0, 1, 0)).cross(out).normalized()
        y = out.cross(x)
        base = len(verts)
        for j in range(rows):
            b = math.pi * (j + 0.04) / (rows - 0.92)
            for i in range(seg):
                a = TAU * i / seg
                u, v = math.sin(b) * math.sin(a), math.sin(b) * math.cos(a)
                p = Vector((s * EYE[0], EYE[1], EYE[2])) + (x * u + y * v + out * math.cos(b)) * EYE_R
                verts.append(tuple(p))
                # across and up the ball, and which eye: +3 for its left, -3 for its right; the back is pushed out of sight
                uvs.append((u + 3.0 * s, v if b < math.pi / 2 else math.copysign(1.0, v)))
        faces += [tuple(base + v for v in f) for f in grid_faces(rows, seg)]
        faces += [tuple(range(base, base + seg)), tuple(range(base + (rows - 1) * seg, base + rows * seg))]
    return mesh("RacHeadEyes", "M_FurEye", verts, faces, uvs)


def whiskers():
    out = Tufts()
    for s in (-1, 1):
        for y, z, way, length in ((-0.112, 0.475, (1.0, 0.10, -0.10), 0.36), (-0.132, 0.460, (1.0, -0.12, -0.14), 0.40),
                                  (-0.152, 0.435, (0.92, -0.34, -0.16), 0.34)):
            out.add((s * 0.090, y, z), (s * way[0], way[1], way[2]), (0, 1, 0), length, 0.0052, 0.18, 2.0)
    return out.build("RacHeadWhiskers", "M_FurWhisker")


def ear():
    """The left ear, about its own root: a cupped leaf, thick at the rim. uv = across -1..1, up 0..1; +10 on the inside."""
    rows, seg = 22, 22
    high, wide = 0.285, 0.142
    verts, uvs = [], []

    def leaf(u, v, inner):
        w = wide * (1 - max(v - 0.40, 0) ** 2 * 2.75) ** 0.5 * (0.80 + 0.25 * smooth(0, 0.35, v))
        cup = 0.080 * (1 - u * u) * (0.35 + 0.65 * math.sin(math.pi * min(v * 0.92 + 0.06, 1)))
        thick = 0.024 * (1 - abs(u) ** 5) * (1 - v ** 9) if inner else 0.0
        fray = 0.010 * noise.noise(Vector((u * 5, v * 7, 3.0))) * (abs(u) ** 3 + v ** 4)
        return (u * w + 0.045 * v * v + fray, v * high, -cup + thick + 0.03 * v)

    for inner in (False, True):
        for j in range(rows):
            v = j / (rows - 1)
            for i in range(seg):
                u = -math.cos(math.pi * i / (seg - 1))
                verts.append(leaf(u, v, inner))
                uvs.append((u + (10.0 if inner else 0.0), v))
    n = rows * seg
    faces = grid_faces(rows, seg, wrap_cols=False)
    faces += [tuple(n + v for v in f) for f in grid_faces(rows, seg, wrap_cols=False)]
    edge = [i for i in range(seg)] + [(j + 1) * seg - 1 for j in range(1, rows)] + [(rows - 1) * seg + i for i in range(seg - 2, -1, -1)] + [j * seg for j in range(rows - 2, 0, -1)]
    faces += [(edge[k], edge[(k + 1) % len(edge)], n + edge[(k + 1) % len(edge)], n + edge[k]) for k in range(len(edge))]
    me = mesh("RacEar", "M_FurEar", verts, faces, uvs)
    return me


# ---------------------------------------------------------------- the body

def body():
    rows, seg = 58, 84
    b = math.pi * (np.arange(rows) + 0.4) / (rows - 0.2)
    a = TAU * np.arange(seg) / seg
    B, A = np.meshgrid(b, a, indexing="ij")
    # shot at a line up its middle instead of a point, so the rows stay level
    h = 0.98 - 0.94 * np.cos(math.pi - B)
    rays = np.stack([np.sin(B) * np.sin(A), 0.55 * np.cos(B), np.sin(B) * np.cos(A)], axis=-1)
    rays /= np.linalg.norm(rays, axis=-1, keepdims=True)
    o = np.stack([np.zeros_like(h), 0.12 + (h - 0.04) * 0.86, 0.07 * np.clip(h - 0.8, 0, 1)], axis=-1)
    t = np.full(h.shape, 2.4)
    for _ in range(90):
        t = np.maximum(t - 0.8 * trunk(o + rays * t[..., None]), 0.0)
    p = o + rays * t[..., None]
    n = normals(trunk, p)
    down = np.clip((1.80 - p[..., 1]) / 1.80, 0, 1)
    lift = clumps(down, A / TAU, 9, 14, 7.0) * np.clip((1.86 - p[..., 1]) / 0.25, 0, 1)
    p = p + (n * 0.075 + np.array([0, -0.055, 0])) * lift[..., None]
    p[..., 1] = np.maximum(p[..., 1], 0.015)
    return skin("RacBody", "M_FurBody", p, np.stack([down, A / TAU], axis=-1))


def feet():
    """Long hind feet, flat on the ground, toes spread."""
    out = Tufts()
    for s in (-1, 1):
        out.add((s * 0.30, 0.10, 0.10), (s * 0.12, -0.05, 1.0), (0, 1, 0), 0.52, 0.150, 0.02, 3.0)
        for k in range(5):
            f = (k - 2) / 2
            out.add((s * 0.33 + f * 0.085, 0.065, 0.42 - 0.05 * abs(f)), (s * 0.12 + f * 0.30, -0.10, 1.0), (0, 1, 0), 0.215, 0.048, 0.10, 3.0)
    return out.build("RacBodyFeet", "M_FurHand")


def chest():
    out = Tufts()
    rng = np.random.default_rng(5)
    for k in range(17):
        a, y = rng.uniform(-0.95, 0.95), 1.02 + 0.055 * k * 0.62
        d = np.array([[math.sin(a), 0.0, math.cos(a)]])
        o = np.array([0.0, y, 0.03])
        p = cast(trunk, o, d, 1.5)
        n = normals(trunk, p)[0]
        out.add(p[0], (n[0] * 0.35, -0.95, n[2] * 0.35), n, rng.uniform(0.15, 0.23), rng.uniform(0.050, 0.068), 0.12, 4.0)
    return out.build("RacBodyChest", "M_FurBody")


def sleeve(name, mat, rows, seg, n, m, radius, seed, lift):
    """Something long and furry, modelled straight along z from 0 to 1. The renderer bends it along a curve (kind 4
    in DEFORM), which also gives it its length, so x and y are in world units and z isn't."""
    t = np.linspace(0, 1, rows)
    a = TAU * np.arange(seg) / seg
    T, A = np.meshgrid(t, a, indexing="ij")
    r = np.vectorize(radius)(T)
    up = clumps(T, A / TAU, n, m, seed)
    r = r * (1 + lift * up)
    p = np.stack([r * np.sin(A), r * np.cos(A), T + 0.35 / n * up * np.clip((1 - T) * 6, 0, 1)], axis=-1)
    return skin(name, mat, p, np.stack([T, A / TAU], axis=-1))


def arm():
    # shoulder, a slim forearm, a tuft where the glove begins
    return sleeve("RacArm", "M_FurArm", 58, 48, 8, 7, lambda t: 0.205 - 0.115 * smooth(0.0, 0.62, t) + 0.012 * smooth(0.62, 0.86, t) - 0.030 * smooth(0.90, 1.0, t), 2.0, 0.34)


def tail():
    return sleeve("RacTail", "M_FurTail", 84, 60, 13, 9,
                  lambda t: 0.085 + 0.135 * smooth(0.0, 0.30, t) - 0.030 * smooth(0.45, 0.85, t) - 0.186 * smooth(0.84, 1.02, t), 9.0, 0.42)


KNUCKLE = 0.165     # where the fingers start to bend, along z (KNUCKLE in DEFORM)


def hand():
    """The right hand, palm down, fingers along z, wrist at the origin. uv = which digit (0 the palm, 1..4, 5 the thumb),
    and how far along it. Fingers are straight here: the renderer curls them (kind 5 in DEFORM)."""
    verts, faces, uvs = [], [], []

    def tube(path, radii, tag, seg=12, flat=1.0):
        base, n = len(verts), len(path)
        for j, (p, r) in enumerate(zip(path, radii)):
            d = (Vector(path[min(j + 1, n - 1)]) - Vector(path[max(j - 1, 0)])).normalized()
            side = Vector((0, 1, 0)).cross(d).normalized()
            up = d.cross(side)
            for i in range(seg):
                a = TAU * i / seg
                verts.append(tuple(Vector(p) + side * math.cos(a) * r + up * math.sin(a) * r * flat))
                uvs.append((tag, j / (n - 1)))
        faces.extend(tuple(base + v for v in f) for f in grid_faces(n, seg))
        faces.extend([tuple(range(base, base + seg)), tuple(range(base + (n - 1) * seg, base + n * seg))])

    def digit(root, way, length, r, tag):
        way = Vector(way).normalized()
        path, radii = [], []
        for j in range(17):
            u = j / 16
            path.append(tuple(Vector(root) + way * length * u))
            knobs = 1 + 0.16 * math.exp(-((u - 0.40) / 0.07) ** 2) + 0.13 * math.exp(-((u - 0.70) / 0.06) ** 2)
            radii.append(r * (1.06 - 0.30 * u) * knobs * (0.55 + 0.45 * smooth(0, 0.10, u)) * (1 - smooth(0.90, 1.02, u) * 0.75))
        tube(path, radii, tag)
        # the claw
        tip = Vector(root) + way * length * 0.93
        tube([tuple(tip + way * 0.046 * u + Vector((0, 0.008 - 0.018 * u * u, 0))) for u in (0, 0.35, 0.7, 1.0)], [r * 0.46, r * 0.40, r * 0.24, 0.0015], tag + 0.5, 8)

    # the palm: a flattened wedge, heel to knuckles
    rows, seg = 14, 26
    base = len(verts)
    for j in range(rows):
        u = j / (rows - 1)
        z = -0.035 + 0.235 * u
        w = (0.060 + 0.052 * smooth(0.05, 0.75, u)) * (1 - 0.40 * smooth(0.84, 1.0, u)) * (0.70 + 0.30 * smooth(0, 0.12, u))
        th = (0.052 - 0.010 * u) * (1 - 0.45 * smooth(0.84, 1.0, u)) * (0.75 + 0.25 * smooth(0, 0.12, u))
        for i in range(seg):
            a = TAU * i / seg
            sq = lambda v: math.copysign(abs(v) ** 0.82, v)
            tendon = 0.006 * max(math.cos(a), 0) * math.cos(math.sin(a) * 11.0) * smooth(0.3, 0.8, u)
            verts.append((sq(math.sin(a)) * w, sq(math.cos(a)) * th + tendon, z))
            uvs.append((0.0, u))
    faces.extend(tuple(base + v for v in f) for f in grid_faces(rows, seg))
    faces.extend([tuple(range(base, base + seg)), tuple(range(base + (rows - 1) * seg, base + rows * seg))])
    for k, (x, splay, length) in enumerate(((0.082, 0.30, 0.215), (0.030, 0.09, 0.262), (-0.026, -0.10, 0.258), (-0.078, -0.30, 0.205))):
        digit((x, 0.004, KNUCKLE - 0.012), (splay, 0.0, 1.0), length, 0.0315 if k in (1, 2) else 0.0285, k + 1.0)
    digit((0.066, -0.008, 0.035), (0.86, -0.08, 0.62), 0.165, 0.030, 5.0)
    return mesh("RacHand", "M_FurHand", verts, faces, uvs)


def build():
    for me in (head(), ruff(), nose(), eyes(), whiskers(), ear(), body(), feet(), chest(), arm(), tail(), hand()):
        node(me.name, (0, 0, 0), mesh=me)
