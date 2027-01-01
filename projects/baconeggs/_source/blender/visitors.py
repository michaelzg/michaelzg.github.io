"""Model whoever turns up at the campfire: a hiker, seen from the shins down, and a raccoon (raccoon.py). Only the
left boot is built; the renderer mirrors it. As in campfire.py there are no textures, and UVs carry what the shaders
need.

Run from the projects/baconeggs/ folder. It writes _source/blender/visitors.blend and _source/models/visitors.glb:

    blender -b --factory-startup --python _source/blender/visitors.py

Boot space: z toward the toe, y up, origin on the ground under the ankle. A foot is about two units long.
"""
import math
import os
import sys

import bpy
from mathutils import Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import raccoon  # noqa: E402
from campfire import TAU, grid_faces, mesh, node, smooth  # noqa: E402

OUT_BLEND = os.path.join(HERE, "visitors.blend")
OUT_GLB = os.path.normpath(os.path.join(HERE, "..", "models", "visitors.glb"))

ANKLE = (0.0, 0.60, -0.15)      # the leg turns about this point (HINGE in hiker.rs)

# The upper is lofted from toe to collar. Each row is a slice: where it meets the top or front of the boot
# (z, y), where it meets the sole or the back (z, y), and its half width.
SLICES = [
    (0.00, 1.330, 0.360, 1.335, 0.290, 0.08), (0.03, 1.300, 0.455, 1.325, 0.255, 0.20),
    (0.08, 1.225, 0.545, 1.280, 0.235, 0.295), (0.15, 1.090, 0.612, 1.170, 0.222, 0.365),
    (0.24, 0.900, 0.655, 0.980, 0.215, 0.400), (0.34, 0.700, 0.710, 0.740, 0.215, 0.392),
    (0.44, 0.535, 0.810, 0.470, 0.215, 0.365), (0.53, 0.420, 0.930, 0.170, 0.215, 0.340),
    (0.62, 0.345, 1.050, -0.330, 0.216, 0.328), (0.70, 0.298, 1.150, -0.660, 0.262, 0.326),
    (0.77, 0.268, 1.235, -0.745, 0.450, 0.320), (0.84, 0.248, 1.315, -0.700, 0.720, 0.312),
    (0.92, 0.236, 1.410, -0.610, 1.060, 0.308), (1.00, 0.240, 1.520, -0.590, 1.440, 0.318),
]


def curve(k, t):
    """Column k of SLICES at t, through every row without corners."""
    rows = SLICES
    i = max(0, min(len(rows) - 2, next((j for j in range(len(rows) - 1) if t <= rows[j + 1][0]), len(rows) - 2)))
    x = lambda j: rows[max(0, min(len(rows) - 1, j))][0]
    y = lambda j: rows[max(0, min(len(rows) - 1, j))][k]
    slope = lambda j: (y(j + 1) - y(j - 1)) / max(x(j + 1) - x(j - 1), 1e-6)
    h = x(i + 1) - x(i)
    u = (t - x(i)) / h
    return ((2 * u**3 - 3 * u**2 + 1) * y(i) + (u**3 - 2 * u**2 + u) * h * slope(i)
            + (3 * u**2 - 2 * u**3) * y(i + 1) + (u**3 - u**2) * h * slope(i + 1))


def swing(z):
    """How far the last bends toward the big toe."""
    return -0.075 * smooth(0.25, 1.35, z) + 0.02 * smooth(-0.2, 0.5, z)


def rise(z):
    """The toe springs up off the ground."""
    return 0.10 * smooth(0.70, 1.45, z) ** 1.4


def last(t, a):
    """The bare form. a = 0 runs up the front, pi along the sole and up the back."""
    fz, fy, bz, by, w = (curve(k, t) for k in range(1, 6))
    fy, by = fy + rise(fz), by + rise(bz)
    c, s = math.cos(a), math.sin(a)
    sole = 1 - smooth(0.55, 0.74, t)
    n = 2.15 + (1.9 * sole if c < 0 else 0.25 * sole)
    bend = lambda v: math.copysign(abs(v) ** (2 / n), v)
    u, v = bend(s), bend(c)
    if c > 0:
        u *= 1 - 0.10 * sole * c                                   # leans in toward the laces
    z, y = (fz + bz) / 2 + (fz - bz) / 2 * v, (fy + by) / 2 + (fy - by) / 2 * v
    return Vector((swing(z) + u * w, y, z))


def outward(t, a):
    e = 2e-3
    t = max(e, min(1 - e, t))
    n = (last(t, a + e) - last(t, a - e)).cross(last(t + e, a) - last(t - e, a))
    n = -n if n.length > 1e-9 else Vector((0, 0, 1))
    n.normalize()
    mid = (last(t, 0) + last(t, math.pi)) / 2
    return n if n.dot(last(t, a) - mid) > 0 else -n


# Where the panels lie, in boot space. boot_fs draws the same lines, so change both together.
def toe_cap(p):
    return p.z - (0.86 + 0.13 * (1 - min(abs(p.x - swing(p.z)) / 0.40, 1) ** 2))


def rand(p):
    return 0.315 + 0.13 * smooth(0.55, 1.15, p.z) + 0.04 * smooth(-0.3, -0.7, p.z) + 0.8 * rise(p.z) - p.y


def counter(p):
    return min(-0.24 - 0.34 * (p.y - 0.55) - p.z, 0.98 - p.y)


def gap(t):
    """Half width of the opening the tongue shows through."""
    return 0.085 + 0.03 * smooth(0.45, 0.95, t)


def leather(t, a):
    p, n = last(t, a), outward(t, a)
    step = lambda d, w=0.010: smooth(-w, w, d)
    d = max(0.018 * step(toe_cap(p)), 0.016 * step(counter(p)), 0.026 * step(rand(p)))
    x = abs(p.x - swing(p.z))
    if math.cos(a) > 0:
        open_ = step(gap(t) - x, 0.012) * smooth(0.385, 0.405, t)
        d -= 0.040 * open_
        d += 0.030 * open_ * (1 - (x / gap(t)) ** 2)                # the tongue is padded
        d += 0.012 * step(gap(t) + 0.13 - x, 0.010) * (1 - open_) * smooth(0.36, 0.385, t)    # eyestay
        # creases where the foot bends
        c = smooth(0.24, 0.29, t) * (1 - smooth(0.385, 0.42, t)) * smooth(0.0, 0.5, math.cos(a))
        d += 0.011 * c * math.sin(t * 190 + 1.6 * math.sin(a * 2.0) + 0.8 * math.sin(a * 5))
    # a padded collar in quilted segments
    pad = smooth(1.13, 1.20, p.y) * smooth(gap(t) + 0.02, gap(t) + 0.10, x if math.cos(a) > 0 else 9)
    if pad > 0:
        roll = abs(math.sin(math.pi * min((p.y - 1.13) / 0.185, 2.0)))
        d += pad * (0.012 + 0.036 * roll ** 0.7)
    d += 0.006 * noise.noise(p * 3.1)
    return p + n * d


def upper():
    rows, seg = 116, 84
    verts, uvs = [], []
    for j in range(rows):
        t = 1 - (1 - j / (rows - 1)) ** 1.06
        for i in range(seg):
            a = TAU * i / seg
            a -= 0.33 * math.sin(2 * a) * 0.5                      # more points up the front, where the detail is
            verts.append(tuple(leather(t, a)))
            uvs.append((t, a / TAU))
    top = verts[-seg:]
    mid = sum((Vector(v) for v in top), Vector()) / seg
    for shrink, up in ((0.955, 0.020), (0.89, 0.018), (0.83, -0.02), (0.80, -0.12), (0.80, -0.42)):
        for v in top:
            p = mid + (Vector(v) - mid) * shrink
            verts.append((p.x, v[1] + up, p.z))
            uvs.append((2.0, 0.5))
    faces = grid_faces(rows + 5, seg)
    faces.append(tuple(range(seg)))
    return mesh("BootUpper", "M_Leather", verts, faces, uvs)


def outline():
    """The sole seen from below, evenly spaced: up the right side from heel to toe, then down the left."""
    def half(z):
        knots = [(-0.45, 0.350), (-0.10, 0.338), (0.20, 0.345), (0.50, 0.400), (0.84, 0.445)]
        if z > 0.84:
            return 0.445 * max(1 - ((z - 0.84) / 0.59) ** 2.35, 0) ** (1 / 2.35)
        if z < -0.45:
            return 0.350 * max(1 - ((-0.45 - z) / 0.33) ** 2.5, 0) ** (1 / 2.5)
        for (z0, a), (z1, b) in zip(knots, knots[1:]):
            if z <= z1:
                return a + (b - a) * smooth(z0, z1, z)
        return 0.445

    side = []
    for i in range(2001):
        z = 0.325 - 1.105 * math.cos(math.pi * i / 2000)
        side.append(Vector((swing(z) + half(z), 0, z)))
    run = [0.0]
    for a, b in zip(side, side[1:]):
        run.append(run[-1] + (b - a).length)
    n, out, k = 120, [], 0
    for i in range(n):
        s = run[-1] * i / (n - 1)
        while k < len(run) - 2 and run[k + 1] < s:
            k += 1
        f = (s - run[k]) / max(run[k + 1] - run[k], 1e-9)
        out.append((side[k].lerp(side[k + 1], f), s))
    left = [(Vector((2 * swing(p.z) - p.x, 0, p.z)), 2 * run[-1] - s) for p, s in reversed(out)]
    return out + left


def sole():
    """Lugged rubber, a pale midsole with a groove round it, and the welt the upper is stitched to."""
    ring = outline()
    n = len(ring)
    # height, how far out, 1 where the lugs are cut
    rows = [(0.000, -0.030, 1), (0.014, 0.000, 1), (0.112, 0.004, 1), (0.124, -0.004, 1), (0.130, -0.022, 0), (0.148, -0.022, 0),
            (0.156, -0.004, 0), (0.205, 0.000, 0), (0.214, -0.012, 0), (0.222, -0.012, 0), (0.230, 0.014, 0), (0.262, 0.018, 0),
            (0.274, 0.006, 0), (0.276, -0.070, 0)]
    verts, uvs = [], []
    for y, out, lug in rows:
        for i, (p, s) in enumerate(ring):
            d = ring[(i + 1) % n][0] - ring[i - 1][0]
            nrm = Vector((d.z, 0, -d.x)).normalized()
            cut = (s / 0.168) % 1.0
            notch = smooth(0.0, 0.07, cut) * (1 - smooth(0.34, 0.41, cut)) if lug else 0
            q = p + nrm * (out - 0.060 * notch)
            arch = 0.075 * smooth(-0.17, -0.11, p.z) * (1 - smooth(0.18, 0.30, p.z)) * max(1 - y / 0.13, 0)
            verts.append((q.x, y + arch + rise(p.z), q.z))
            uvs.append((s, y))
    faces = grid_faces(len(rows), n)
    half = n // 2
    faces += [(i, i + 1, n - 2 - i, n - 1 - i) for i in range(half - 1)]          # the tread
    top = (len(rows) - 1) * n
    faces += [(top + i, top + n - 1 - i, top + n - 2 - i, top + i + 1) for i in range(half - 1)]
    return mesh("BootSole", "M_Sole", verts, faces, uvs)


def through(points, n):
    """A smooth line through the points."""
    out = []
    for i in range(n):
        u = i / (n - 1) * (len(points) - 1)
        k = min(int(u), len(points) - 2)
        f = u - k
        g = lambda j: points[max(0, min(len(points) - 1, j))]
        a, b, c, d = g(k - 1), g(k), g(k + 1), g(k + 2)
        out.append(0.5 * ((2 * b) + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f * f + (3 * b - a - 3 * c + d) * f**3))
    return out


class Parts:
    """Several small shapes gathered into one mesh."""

    def __init__(self):
        self.verts, self.faces, self.uvs = [], [], []

    def tube(self, points, r, flop=lambda u: 0.0, n=26, sides=8, flat=1.0):
        path, base = through(points, n), len(self.verts)
        for j, p in enumerate(path):
            d = (path[min(j + 1, n - 1)] - path[max(j - 1, 0)]).normalized()
            side = d.cross(Vector((0, 0.35, 1))).normalized()
            up = side.cross(d)
            rr = r * (0.55 if j in (0, n - 1) else 1)
            for i in range(sides):
                a = TAU * i / sides
                self.verts.append(tuple(p + side * math.cos(a) * rr + up * math.sin(a) * rr * flat))
                self.uvs.append((j / (n - 1), flop(j / (n - 1))))
        self.faces += [tuple(base + v for v in f) for f in grid_faces(n, sides)]
        self.faces += [tuple(range(base, base + sides)), tuple(range(base + (n - 1) * sides, base + n * sides))]

    def ball(self, at, nrm, r, flat, hole=0.0):
        """A stud, pressed flat along nrm."""
        base, rows, seg = len(self.verts), 6, 10
        x = nrm.cross(Vector((0.3, 1, 0.2))).normalized()
        y = nrm.cross(x)
        for j in range(rows):
            b = math.pi * (j + 0.02) / (rows - 0.96)
            for i in range(seg):
                a = TAU * i / seg
                q = (x * math.cos(a) + y * math.sin(a)) * math.sin(b) * r + nrm * math.cos(b) * r * flat
                self.verts.append(tuple(at + q))
                self.uvs.append((i / seg, b / math.pi))
        self.faces += [tuple(base + v for v in f) for f in grid_faces(rows, seg)]
        self.faces += [tuple(range(base, base + seg)), tuple(range(base + (rows - 1) * seg, base + rows * seg))]

    def build(self, name, mat):
        return mesh(name, mat, self.verts, self.faces, self.uvs)


def beside(t, side, d, lift):
    """A point on the front of the boot, d to one side of its middle, and which way the leather faces there."""
    lo, hi = 0.0, 1.4
    for _ in range(24):
        a = (lo + hi) / 2
        p = last(t, a)
        lo, hi = (a, hi) if abs(p.x - swing(p.z)) < d else (lo, a)
    a = side * (lo + hi) / 2
    n = outward(t, a)
    return leather(t, a) + n * lift, n


def laces():
    lace, metal = Parts(), Parts()
    holes = [0.432, 0.495, 0.560, 0.628, 0.700, 0.772, 0.846, 0.915]
    d = [gap(t) + 0.050 for t in holes]
    for i, t in enumerate(holes):
        for s in (-1, 1):
            p, n = beside(t, s, d[i], 0.004)
            hook = i >= 5
            metal.ball(p + n * (0.012 if hook else 0.002), n, 0.034 if hook else 0.036, 0.75 if hook else 0.42)
    a, b = beside(holes[0], -1, d[0], 0.014)[0], beside(holes[0], 1, d[0], 0.014)[0]
    lace.tube([a, (a + b) / 2 + outward(holes[0], 0) * 0.035, b], 0.0235, flat=0.72)
    for i in range(len(holes) - 1):
        for s in (-1, 1):
            p, n = beside(holes[i], s, d[i], 0.016)
            q, m = beside(holes[i + 1], -s, d[i + 1], 0.016)
            t = (holes[i] + holes[i + 1]) / 2
            up = outward(t, 0)
            mid = (p + q) / 2 + up * (0.034 if s > 0 else 0.052)
            lace.tube([p, p.lerp(mid, 0.55) + up * 0.008, mid, mid.lerp(q, 0.45) + up * 0.008, q], 0.0235, n=14, sides=6, flat=0.72)
    # the bow
    t = 0.935
    up = outward(t, 0)
    k = leather(t, 0) + up * 0.050
    for s in (-1, 1):
        p, _ = beside(holes[-1], s, d[-1], 0.014)
        lace.tube([p, p.lerp(k, 0.5) + up * 0.014, k], 0.0235, n=12, flat=0.72)
        o = lambda x, y, z: k + Vector((s * x, y, z))
        droop = 0.03 if s > 0 else 0.0
        lace.tube([k, o(0.10, 0.075, 0.055), o(0.235, 0.045 - droop, 0.075), o(0.300, -0.075 - droop, 0.055), o(0.225, -0.150 - droop, 0.045),
                   o(0.105, -0.060, 0.055), k], 0.0225, lambda u: math.sin(math.pi * u) ** 1.2, n=32, flat=0.72)
        lace.tube([k, o(0.045, -0.060, 0.055), o(0.095, -0.185 - droop, 0.060), o(0.075 + droop, -0.335 - droop, 0.050)], 0.0215,
                  lambda u: u ** 1.4, n=18, flat=0.72)
    lace.ball(k + up * 0.006, up, 0.046, 0.8)
    return lace.build("BootLace", "M_Lace"), metal.build("BootMetal", "M_Brass")


# ---------------------------------------------------------------- the leg, from the ankle up

def turned(rows, seg, shape):
    """rows of (height, function of angle giving radius x, radius z), wrapped round the shin."""
    verts, uvs = [], []
    for y in rows:
        for i in range(seg):
            a = TAU * i / seg
            rx, rz, dy = shape(y, a)
            verts.append((rx * math.sin(a), y + dy, -0.035 + rz * math.cos(a)))
            uvs.append((a / TAU, y))
    return verts, uvs


def sock():
    """Ragg wool: slouched folds, then the top turned over into a ribbed cuff."""
    seg = 132
    rows = [0.62 + 0.42 * i / 21 for i in range(22)]
    rib = lambda a: 0.5 + 0.5 * math.cos(33 * a)

    def tube(y, a):
        slouch = 0.026 * math.sin(y * 21 + 1.3 * math.sin(a + 0.5) + 0.6 * math.sin(3 * a)) * smooth(0.62, 0.80, y)
        r = 1 + 0.030 * rib(a)
        return (0.248 + slouch) * r, (0.312 + slouch) * r, 0.0

    verts, uvs = turned(rows, seg, tube)
    # over the top and back down outside
    fold = [(1.000, 0.030), (1.010, 0.062), (1.035, 0.076), (1.080, 0.082), (1.140, 0.082), (1.200, 0.080), (1.260, 0.078), (1.310, 0.070),
            (1.335, 0.050), (1.340, 0.020)]
    for y, out in fold:
        for i in range(seg):
            a = TAU * i / seg
            r = 1 + 0.052 * rib(a)
            sag = 0.022 * math.sin(2 * a + 0.7) + 0.012 * math.sin(5 * a)
            verts.append(((0.262 + out) * r * math.sin(a), y + sag, -0.035 + (0.326 + out) * r * math.cos(a)))
            uvs.append((a / TAU, y))
    faces = grid_faces(len(rows) + len(fold), seg)
    return mesh("LegSock", "M_Wool", verts, faces, uvs)


def trousers():
    seg = 72
    lift = [1.250, 1.246, 1.262, 1.300, 1.360, 1.430, 1.490, 1.515, 1.520, 1.512, 1.530]
    out = [-0.050, 0.010, 0.048, 0.060, 0.064, 0.064, 0.058, 0.040, 0.012, -0.004, 0.000]
    rows = lift + [1.56 + 2.25 * i / 43 for i in range(44)]
    hem = dict(zip(lift, out))

    def cloth(y, a):
        swell = 0.10 * smooth(1.4, 3.0, y)
        # long soft folds that hang from the knee and stack up on the hem
        n = noise.noise(Vector((math.sin(a) * 1.5, y * 0.85, math.cos(a) * 1.5)))
        fine = noise.noise(Vector((math.sin(a) * 3.2 + 4, y * 2.6 + 0.8 * math.sin(a), math.cos(a) * 3.2)))
        stack = math.sin(y * 15 + 2.2 * math.sin(a + 0.8) + 1.1 * math.sin(2 * a)) * (1 - smooth(1.55, 2.3, y)) * smooth(1.50, 1.60, y)
        f = 0.075 * n + 0.030 * fine + 0.022 * stack
        o = hem.get(y, 0.0)
        f *= 0.35 if y in hem else 1.0
        return 0.395 + swell + f + o, 0.455 + swell + f + o, 0.020 * math.sin(2 * a) + 0.010 * math.sin(3 * a + 1)

    verts, uvs = turned(rows, seg, cloth)
    return mesh("LegCloth", "M_Cloth", verts, grid_faces(len(rows), seg), uvs)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    boot = node("Boot", (0, 0, 0))
    lace, metal = laces()
    for me in (upper(), sole(), lace, metal):
        node(me.name, (0, 0, 0), boot, mesh=me)
    leg = node("Leg", ANKLE)
    for me in (sock(), trousers()):
        node(me.name, (0, 0, 0), leg, mesh=me)
    raccoon.build()
    bpy.ops.wm.save_as_mainfile(filepath=OUT_BLEND, compress=True)
    bpy.ops.export_scene.gltf(filepath=OUT_GLB, export_format="GLB", export_yup=True, export_cameras=False,
                              export_lights=False, export_animations=False)
    tris = sum(len(p.vertices) - 2 for m in bpy.data.meshes for p in m.polygons)
    print(f"BUILT objects={len(bpy.data.objects)} tris={tris} glb={os.path.getsize(OUT_GLB)}")


if __name__ == "__main__":
    main()
