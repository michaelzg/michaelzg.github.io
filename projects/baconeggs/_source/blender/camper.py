"""A camper offering a split log to the little fire.

Run from projects/baconeggs with blender -b --factory-startup --python _source/blender/camper.py
The basis hand fits over Log1 at 84% scale in log space. Two keys release the log.
The other pair are a relaxed and a cupped pose in the kneeling camper's wrist space.
Everything is authored y-up, like campfire.py. The other hand is mirrored in the renderer.
"""

import math
import os
import sys
from itertools import pairwise

import bpy
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
from campfire import TAU, grid_faces, mesh, node, smooth, to_blender  # noqa: E402

OUT_GLB = os.path.normpath(os.path.join(HERE, "..", "models", "camper.glb"))
WRIST = Vector((1.74, 0.365, -0.14))
ALONG = Vector((1, 0.48, -0.11)).normalized()
UP = Vector((0, 0, 1)).cross(ALONG).normalized()
FRONT = ALONG.cross(UP)


class Surface:
    def __init__(self):
        self.verts, self.uv, self.faces = [], [], []

    def point(self, p, uv=(0.0, 0.0)):
        self.uv.append(uv)
        self.verts.append(p)
        return len(self.verts) - 1

    def bridge(self, a, b, wrap=True):
        for i in range(0 if wrap else 1, len(a)):
            self.faces.append((a[i - 1], a[i], b[i], b[i - 1]))

    def build(self, name, **poses):
        me = mesh(name, "M_" + name, self.verts, self.faces, self.uv, closed=name != "Nail")
        ob = node(name, (0, 0, 0), mesh=me)
        if poses:
            ob.shape_key_add(name="Grip")
            for label, target in poses.items():
                assert self.faces == target.faces
                key = ob.shape_key_add(name=label)
                for v, p in zip(key.data, target.verts):
                    v.co = to_blender(p)
            sub = ob.modifiers.new("Soft edges", "SUBSURF")
            sub.levels = sub.render_levels = 1
            sub.uv_smooth = "NONE"
        return ob


# Knuckle, first and second bend and pad centres, then the tip. In the grip the index stretches
# across the split face while the ring and little fingers get further underneath the bark.
GRIP = [
    [(0.986, 0.279, 0.041), (0.792, 0.17, 0.353), (0.707, -0.061, 0.43), (0.70, -0.201, 0.342), (0.715, -0.251, 0.287)],
    [(1.126, 0.244, 0.142), (0.998, 0.084, 0.415), (0.925, -0.142, 0.382), (0.948, -0.276, 0.253), (0.974, -0.307, 0.184)],
    [(1.265, 0.212, 0.223), (1.195, 0.025, 0.418), (1.156, -0.171, 0.352), (1.172, -0.292, 0.221), (1.194, -0.313, 0.162)],
    [(1.429, 0.193, 0.263), (1.38, 0.047, 0.388), (1.354, -0.109, 0.369), (1.342, -0.231, 0.284), (1.354, -0.27, 0.246)],
    [(1.473, 0.359, -0.298), (1.302, 0.267, -0.378), (1.215, 0.098, -0.404), (1.189, -0.086, -0.375), (1.19, -0.167, -0.338)],
]
# At release the fingers first sweep outwards, rounding the edge of the wood. A straight
# blend from Grip to Open would draw the fingertips through the solid log.
RELEASE = [
    [(0.943, 0.294, 0.051), (0.676, 0.27, 0.272), (0.545, 0.222, 0.448), (0.498, 0.122, 0.552), (0.494, 0.071, 0.602)],
    [(1.09, 0.275, 0.152), (0.884, 0.226, 0.405), (0.778, 0.154, 0.601), (0.746, 0.047, 0.708), (0.742, 0.002, 0.751)],
    [(1.256, 0.261, 0.221), (1.062, 0.196, 0.44), (0.977, 0.088, 0.602), (0.948, -0.014, 0.690), (0.942, -0.076, 0.726)],
    [(1.406, 0.243, 0.241), (1.291, 0.164, 0.425), (1.243, 0.073, 0.546), (1.214, -0.031, 0.612), (1.21, -0.082, 0.628)],
    [(1.463, 0.35, -0.343), (1.3, 0.294, -0.493), (1.163, 0.18, -0.594), (1.084, 0.019, -0.598), (1.069, -0.053, -0.576)],
]
OPEN = [
    [(1.093, 0.337, -0.399), (0.77, 0.339, -0.457), (0.561, 0.304, -0.49), (0.436, 0.257, -0.51), (0.38, 0.223, -0.52)],
    [(1.049, 0.349, -0.219), (0.72, 0.331, -0.224), (0.495, 0.279, -0.23), (0.358, 0.223, -0.232), (0.303, 0.19, -0.235)],
    [(1.077, 0.337, -0.046), (0.792, 0.31, -0.002), (0.596, 0.244, 0.025), (0.471, 0.172, 0.039), (0.42, 0.126, 0.043)],
    [(1.154, 0.302, 0.102), (0.936, 0.26, 0.173), (0.78, 0.196, 0.225), (0.679, 0.124, 0.251), (0.643, 0.084, 0.263)],
    [(1.46, 0.33, -0.38), (1.343, 0.249, -0.521), (1.163, 0.156, -0.617), (1.016, 0.081, -0.614), (0.941, 0.047, -0.59)],
]


def digit(skin, nails, root, i, pose, opened, directions=None):
    """Loft over the phalanges with a slight swell over each joint and a flattened nail bed."""
    pts = list(map(Vector, pose[i]))
    thumb = i == 4
    radius = [0.085, 0.087, 0.08, 0.069, 0.102][i]
    if directions is not None:
        back = list(map(Vector, directions))
    elif opened:
        back = [Vector((0, 1, -0.1 if not thumb else -1))] * 5
    elif pose is RELEASE and not thumb:
        back = [Vector((0, math.cos(a), math.sin(a))) for a in (0.27, 0.31, 0.55, 0.88, 1.1)]
    elif thumb:
        back = list(map(Vector, [(0, 0.6, -1), (0, 0.3, -1), (0, 0, -1), (0, -0.25, -1), (0, -0.5, -1)]))
    else:
        back = [Vector((0, math.cos(a), math.sin(a))) for a in (0.42, 1.15, 1.88, 2.38, 2.63)]

    dirs = [(b - a).normalized() for a, b in pairwise(pts)]

    def frame(u):
        j = min(int(u), 3)
        v = u - j
        p = pts[j].lerp(pts[j + 1], v)
        # Round off the elbows without shortening the fingertips.
        t = dirs[j]
        if v < 0.5 and j:
            t = dirs[j - 1].lerp(t, 0.5 + v)
        if v > 0.5 and j < 3:
            t = t.lerp(dirs[j + 1], v - 0.5)
        w = back[j].lerp(back[j + 1], v).cross(t).normalized()
        return p, w, t.cross(w).normalized()

    prev = root
    # u, relative radius, warmth, crease at a joint
    for u, r, tint, crease in [
        (0.27, 1.12, 0.31, 0),
        (0.69, 0.97, 0.15, 0),
        (0.91, 1.02, 0.57, 0.22),
        (1, 1.04, 0.70, 0.16),
        (1.13, 0.97, 0.41, 0.44),
        (1.59, 0.91, 0.24, 0),
        (1.90, 0.91, 0.44, 0.13),
        (2, 0.94, 0.55, 0.12),
        (2.14, 0.86, 0.45, 0.46),
        (2.6, 0.86, 0.66, 0),
        (3, 0.83, 0.79, 0),
        (3.51, 0.68, 0.92, 0),
        (3.91, 0.36, 1, 0),
    ]:
        p, w, b = frame(u)
        ring = []
        for k in range(8):
            angle = k * TAU / 8
            side, out = -math.cos(angle), math.sin(angle)
            # A fuller pad opposite a flattened nail.
            lift = out * (1.08 if out < 0 else 1.0 - 0.16 * smooth(2.1, 2.6, u))
            q = p + (w * side + b * lift) * (r * radius)
            ring.append(skin.point(q, (tint, crease * (1 - abs(side)))))
        skin.bridge(prev, ring)
        prev = ring
    tip = skin.point(pts[4], (1.0, 0.0))
    skin.faces.extend((prev[k - 1], prev[k], tip) for k in range(8))

    prev = None
    for u, breadth, high in [
        (2.27, 0.21, 0.61),
        (2.34, 0.46, 0.647),
        (2.53, 0.62, 0.672),
        (3, 0.64, 0.65),
        (3.35, 0.56, 0.566),
        (3.50, 0.43, 0.497),
        (3.56, 0.19, 0.447),
    ]:
        p, w, b = frame(u)
        row = []
        for k in range(-3, 4):
            side = k / 3 * breadth
            q = p + (w * side + b * (high - side * side * 0.47)) * radius
            row.append(nails.point(q, (0.5 + side * 0.75, (u - 2.27) / 1.29)))
        if prev:
            nails.bridge(row, prev, False)
        prev = row


def hand(pose, *, opened=False, thumb_back=None, index_back=None, warming=False):
    skin, nails = Surface(), Surface()
    origin, axis, up, front = WRIST, ALONG, UP, FRONT
    if warming:
        origin = Vector((0, 0, 0))
        axis, up, front = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
    mcp = [Vector(finger[0]) for finger in pose[:4]]
    # The palm has eight spans on each side, plus two on each edge. Three shared webs split
    # its last ring into four separate loops for the fingers, without seams or intersections.
    rings = []
    for j, (along, width, depth) in enumerate(
        [
            (0.38, 0.227, 0.178),
            (0.064, 0.201, 0.145),
            (-0.02, 0.211, 0.143),
            (-0.155, 0.274, 0.152),
            (-0.324, 0.311, 0.149),
            (-0.47, 0.33, 0.119),
            (-0.616, 0.342, 0.100),
        ]
    ):
        bend = smooth(0, -0.616, along)
        ring = []
        for k in range(20):
            a = TAU * k / 20
            d = math.sin(a)
            s = -math.cos(a)
            # Flatten broad faces of the palm progressively from wrist to knuckles.
            u = s * (1 - bend) + max(-1, min(1, ((k if k < 10 else 20 - k) - 5) / 4)) * bend
            h = math.copysign(abs(d) ** (0.92 - 0.6 * bend), d)
            p = origin + axis * along + front * (width * u) + up * (depth * h)
            if along < 0:
                q = max(0.0, min(3.0, 1.5 + u * 2))
                index = min(2, int(q))
                joint = mcp[index].lerp(mcp[index + 1], q - index)
                w = (mcp[index + 1] - mcp[index]).normalized()
                if abs(u) > 0.75:
                    joint += w * ((abs(u) - 0.75) * math.copysign(width, u))
                # Small ridges on the back, softer hollows just behind the fingers.
                rise = h * depth + (0.018 if k % 2 == 0 else -0.005) * bend * max(0.0, d)
                top = Vector((0, 1, 0)) if opened else Vector((0, 0.93, 0.36))
                if k in (0, 10):
                    rise = 0
                f = min(1.0, -along / 0.616)
                base = origin + front * (width * u) + up * (depth * h)
                p = base.lerp(joint + top * rise, f)
                arch = 0.027 if warming else (0.086 if opened else 0.056)
                p.y += arch * math.sin(f * math.pi)
                if not opened:
                    p.z -= 0.036 * math.sin(f * math.pi)
            ring.append(skin.point(p, (bend**2 * 0.48, 0.15 if j == 2 else 0)))
        if rings:
            for k in range(20):
                if j in (3, 4) and k in (0, 1):
                    continue  # opening for the thumb
                skin.faces.append((rings[-1][k - 1], rings[-1][k], ring[k], ring[k - 1]))
        rings.append(ring)
    skin.faces.append(tuple(rings[0]))
    loop = rings[-1]
    webs = [loop[0]]
    for i in range(3):
        mid = mcp[i].lerp(mcp[i + 1], 0.5)
        webs.append(skin.point(mid, (0.23, 0.6)))
    webs.append(loop[10])
    for i in range(4):
        j = 2 * i
        root = [webs[i], loop[j + 1], loop[j + 2], loop[j + 3], webs[i + 1], loop[-j - 3], loop[-j - 2], loop[-j - 1]]
        digit(skin, nails, root, i, pose, opened, index_back if i == 0 else None)
    thumb = [rings[j][k] for j, k in [(2, 0), (2, 1), (3, 1), (4, 1), (4, 0), (4, -1), (3, -1), (2, -1)]]
    digit(skin, nails, thumb, 4, pose, opened, thumb_back)
    return skin, nails


def warming_hand(rest):
    """Knuckles follow a shallow arch. Curl the last two fingers first and
    keep the middle and ring fingers together. Both poses use the same bones."""
    fingers = []
    for x, y, z, length, spread, curl in [
        (-0.690, 0.014, -0.250, 0.680, -0.054, 0.19),
        (-0.739, 0.037, -0.073, 0.728, -0.012, 0.24),
        (-0.696, 0.022,  0.098, 0.662,  0.012, 0.26),
        (-0.613, -0.030, 0.251, 0.531,  0.054, 0.32),
    ]:
        joints = [Vector((x, y, z))]
        for fraction, angle in [(0.45, -0.04), (0.28, curl), (0.18, 1.40 * curl), (0.09, 1.48 * curl)]:
            angle += rest * (0.18 + angle * 0.88)
            axis = Vector((-math.cos(angle), -math.sin(angle), spread * (1 - rest * 0.55))).normalized()
            joints.append(joints[-1] + axis * (length * fraction))
        fingers.append(joints)
    # The thumb opposes the fingers, with its pad below the index knuckle.
    thumb = [(-0.245, -0.025, -0.264), (-0.432, -0.064, -0.392),
             (-0.639, -0.048, -0.510), (-0.789, -0.010, -0.539), (-0.874, -0.015, -0.532)]
    fingers.append([(x, y - rest * (x + 0.25) ** 2 * 0.43, z + rest * (x + 0.25) ** 2 * 0.27) for x, y, z in thumb])
    parts = hand(fingers, warming=True, opened=True, thumb_back=[(0, 0.65, -1)] * 5)
    # About seven tenths of the elbow-to-wrist length, measured to the middle fingertip.
    for surface in parts:
        surface.verts = [v * 0.745 for v in surface.verts]
    return parts


def sleeve():
    """Ribbed wool, a stitched rolled edge, then uneven down-filled baffles up the sleeve."""
    cuff, shell, piping, stitch = Surface(), Surface(), Surface(), Surface()

    def tube(surface, rows, n, point):
        first = len(surface.verts)
        for t in rows:
            for i in range(n):
                a = i * TAU / n
                s, height, width = point(t, a)
                p = WRIST + ALONG * s + UP * (height * math.cos(a)) + FRONT * (width * math.sin(a))
                surface.point(p, (a / TAU, s))
        surface.faces.extend(tuple(first + k for k in f) for f in grid_faces(len(rows), n, wrap_rows=True))

    def knit(row, a):
        s, r = row
        w = 0.007 * math.cos(30 * a + 0.65 * s)
        s += 0.015 * math.cos(2 * a) + 0.008 * math.cos(5 * a)
        return s, r + 0.008 * math.sin(2 * a) + w, r + 0.05 + w

    tube(
        cuff,
        [
            (0.38, 0.147),
            (0.045, 0.143),
            (0.001, 0.145),
            (-0.018, 0.161),
            (-0.017, 0.186),
            (0.002, 0.205),
            (0.027, 0.211),
            (0.069, 0.214),
            (0.18, 0.219),
            (0.29, 0.219),
            (0.39, 0.201),
        ],
        120,
        knit,
    )
    for t in [0.063, 0.139]:
        tube(piping, [(t - 0.012, 0.210), (t - 0.011, 0.218), (t + 0.011, 0.220), (t + 0.012, 0.210)], 120, knit)

    def coat(row, a):
        s, r = row
        wave = math.sin(a * 2 + s * 2.6)
        fold = 0.024 * wave + 0.018 * math.sin(5 * a + 3 * s)
        n = noise.noise(Vector((math.cos(a) * 2.7, math.sin(a) * 2.7, s * 4)))
        r += fold + 0.028 * n + 0.025 * math.sin(3 * a + s * 1.7)
        s += 0.034 * math.sin(a * 2 + 0.5) + 0.016 * math.cos(3 * a) + 0.025 * wave
        return s, r, r + 0.022

    rows = [(0.38, 0.17), (0.27, 0.19), (0.25, 0.25), (0.264, 0.313), (0.288, 0.322), (0.336, 0.322), (0.36, 0.312), (0.384, 0.287)]
    at = 0.384
    for length in [0.38, 0.54, 0.60, 0.66, 0.69, 0.73, 0.73, 1.0, 1.0, 1.0, 1.0, 1.0]:
        for i in range(1, 12):
            u = i / 11
            s = at + length * u
            bulge = math.sin(math.pi * u) ** 0.59
            r = 0.287 + 0.091 * bulge + 0.136 * smooth(0.38, 2.4, s)
            rows.append((s, r))
        at += length
    tube(shell, rows + [(at, 0.14)], 48, coat)
    tube(stitch, [(0.32, 0.312), (0.317, 0.327), (0.33, 0.327), (0.333, 0.312)], 48, coat)
    for s, name in [(cuff, "Cuff"), (shell, "Jacket"), (piping, "Piping"), (stitch, "Stitch")]:
        s.build(name)


def fit_nails(nails, hand):
    """Bend the nail plates to follow the fingertip pads in every pose."""
    skin = BVHTree.FromPolygons([v.co for v in hand.vertices], [p.vertices for p in hand.polygons])
    points = []
    for v in nails.vertices:
        p, normal, _, _ = skin.find_nearest(v.co)
        points.append(p + normal * 0.0024)
    for v, p in zip(nails.vertices, points):
        v.co = p
    nails.update()


def kneeling():
    """Seated on the heels. Legs and coat share the hip pivot. The sleeves
    point along +x from wrist to elbow and from elbow to shoulder."""
    from camper_head import head

    def loft(surface, rows, along_x=False, segments=32, wrinkle=0.0):
        prev = None
        for x, y, z, r, width in rows:
            ring = []
            for i in range(segments):
                a = i * TAU / segments
                t = x if along_x else y
                w = wrinkle * (math.sin(a * 3 + t * 4) + 0.61 * math.cos(a * 5 - t * 6))
                d = (r + w) * math.cos(a)
                p = (x, y + d) if along_x else (x + d, y)
                ring.append(surface.point((*p, z + (width + w) * math.sin(a)), (i / segments, t)))
            if prev:
                surface.bridge(prev, ring)
            else:
                surface.faces.append(tuple(ring))
            prev = ring
        surface.faces.append(tuple(prev))

    def sweep(surface, rows, sample, segments=40):
        """Join closed sections of a garment, including both end caps."""
        prev = None
        for row in rows:
            ring = [surface.point(*sample(row, TAU * i / segments)) for i in range(segments)]
            if prev:
                surface.bridge(prev, ring)
            else:
                surface.faces.append(tuple(ring))
            prev = ring
        surface.faces.append(tuple(prev))

    # Shape the whole sleeve first. The quilting only draws the fabric
    # in a little at the stitch lines. The inside elbow bunches more.
    def sleeve_point(t, radius, a, upper):
        c, s = math.cos(a), math.sin(a)
        elbow = t if upper else 1.48 - t
        ease = smooth(-0.20, 0.24, elbow) * smooth(1.88 if upper else 1.22, 1.04, elbow)
        t += ease * (0.070 * c + 0.044 * math.sin(2*a - 1.5*elbow))
        crease = math.exp(-((elbow - 0.34) / 0.30)**2)
        radius += ease * (0.007 * math.cos(3*a + elbow) + 0.005 * math.sin(5*a - 3*elbow))
        radius += 0.013 * crease * math.sin(3*a - 10*elbow)
        return (t, radius * c, (radius + 0.016) * s)

    forearm, upper = Surface(), Surface()
    sweep(forearm, [
        (0.242, 0.151), (0.249, 0.187), (0.269, 0.218), (0.304, 0.234),
        (0.350, 0.241), (0.368, 0.234), (0.391, 0.244), (0.45, 0.257),
        (0.59, 0.273), (0.74, 0.282), (0.80, 0.276), (0.83, 0.259),
        (0.85, 0.274), (0.92, 0.292), (1.07, 0.302), (1.16, 0.298),
        (1.21, 0.279), (1.24, 0.294), (1.32, 0.308), (1.45, 0.306),
        (1.55, 0.295), (1.64, 0.258), (1.71, 0.190), (1.76, 0.080),
    ], lambda row, a: (sleeve_point(*row, a, False), (a / TAU, row[0])))
    forearm.build("Forearm")
    sweep(upper, [
        (-0.284, 0.052), (-0.263, 0.131), (-0.200, 0.214), (-0.109, 0.271),
        (0, 0.294), (0.14, 0.301), (0.26, 0.296), (0.32, 0.281),
        (0.36, 0.269), (0.40, 0.287), (0.52, 0.307), (0.67, 0.311),
        (0.77, 0.304), (0.82, 0.289), (0.845, 0.298), (0.90, 0.316),
        (1.00, 0.320), (1.20, 0.328), (1.40, 0.336), (1.48, 0.332),
        (1.52, 0.318), (1.56, 0.332), (1.64, 0.340), (1.72, 0.339),
        (1.80, 0.320), (1.89, 0.272), (1.96, 0.198), (2.00, 0.108), (2.01, 0.048),
    ], lambda row, a: (sleeve_point(*row, a, True), (a / TAU, row[0])))

    # A raised compass badge, stitched around the curve of the upper arm.
    # The disk uses its own UV island with the shoulder at twelve o'clock.
    def badge(row, angle):
        r, lift = row
        x, y = r * math.cos(angle), r * math.sin(angle)
        t = 1.20 + 0.172 * x
        p = sleeve_point(t, 0.328 + 0.040 * (t - 1.20) + lift, 1.01 + 0.50 * y, True)
        return p, (3 + x, y)

    sweep(upper, [(0.98, -0.012), (1, 0.006), (0.93, 0.019), (0.79, 0.016),
                  (0.60, 0.016), (0.32, 0.018), (0.08, 0.019)], badge, 32)
    upper.build("Upper")

    # Flare over the hips, take in the sides, then ease across the
    # shoulders. The quilt lines dip toward the fastening at the front.
    coat, zipper, scarf = Surface(), Surface(), Surface()
    panels = [
        (-0.29, 0.56, 0.80), (-0.27, 0.64, 0.92), (-0.22, 0.68, 0.98),
        (-0.12, 0.69, 1.00), (-0.08, 0.68, 0.98), (-0.055, 0.665, 0.951),
        (0.02, 0.69, 0.975), (0.14, 0.68, 0.96), (0.29, 0.65, 0.915),
        (0.35, 0.62, 0.87), (0.38, 0.605, 0.85), (0.43, 0.62, 0.854),
        (0.55, 0.61, 0.82), (0.70, 0.58, 0.785), (0.80, 0.552, 0.753),
        (0.84, 0.54, 0.735), (0.90, 0.563, 0.75), (1.06, 0.594, 0.78),
        (1.22, 0.612, 0.826), (1.29, 0.611, 0.835), (1.33, 0.595, 0.826),
        (1.37, 0.625, 0.856), (1.46, 0.662, 0.885), (1.61, 0.682, 0.913),
        (1.72, 0.665, 0.924), (1.78, 0.635, 0.921), (1.82, 0.616, 0.91),
        (1.86, 0.628, 0.936), (2.01, 0.595, 0.967), (2.13, 0.557, 0.985),
        (2.22, 0.498, 0.935), (2.29, 0.431, 0.831), (2.37, 0.377, 0.66),
        (2.41, 0.305, 0.460),
    ]

    def jacket(row, a):
        y, depth, width = row
        c, s = math.cos(a), math.sin(a)
        ease = smooth(-0.05, 0.56, y) * smooth(2.35, 1.83, y)
        tuck = math.exp(-((abs(s) - 0.72 + 0.065 * ease) / 0.063)**2)
        fold = 0.009 * math.cos(4*a - 3*y) + 0.006 * math.sin(6*a + 5*y)
        fold -= 0.022 * tuck
        h = y + ease * (0.127 * s*s + 0.035 * c) + 0.022 * math.sin(2*a + 1.6*y)
        x = (depth + fold) * c - 0.044 * math.exp(-((y - 1.61) / 0.47)**2)
        return (x, h, (width + fold) * s), (a / TAU, y)

    sweep(coat, panels, jacket, 56)
    coat.build("Coat")
    # Track the changing depth of the shell so the zipper sits flush.
    front = [jacket(row, math.pi)[0] for row in panels[3:-3]]
    loft(zipper, [(x - 0.005, y, 0, 0.019, 0.029) for x, y, _ in front], segments=10)
    loft(zipper, [(-0.755, 1.52, 0, 0.02, 0.045), (-0.755, 1.56, 0, 0.032, 0.054),
                  (-0.72, 1.72, 0, 0.025, 0.027), (-0.69, 1.76, 0, 0.036, 0.045)], segments=12)

    # The cowl gathers beneath the chin and rises at the nape. Let
    # successive folds lean across one another toward the near shoulder.
    def wrap(row, a):
        h, r, tilt = row
        c, s = math.cos(a), math.sin(a)
        r += 0.021 * math.sin(3*a + 3*h) + 0.009 * math.cos(6*a - 2*h)
        y = h + tilt * s + 0.128 * c - 0.070 * c*c + 0.022 * math.sin(2*a + h)
        return (-0.10 + r*c, y, 1.10*r*s), (a / TAU, h)

    sweep(scarf, [
        (2.15, 0.42, 0.12), (2.18, 0.57, 0.12), (2.23, 0.673, 0.12),
        (2.29, 0.723, 0.116), (2.35, 0.738, 0.10), (2.40, 0.715, 0.075),
        (2.43, 0.683, 0.054), (2.46, 0.679, 0.032), (2.51, 0.702, -0.006),
        (2.567, 0.701, -0.046), (2.61, 0.676, -0.068), (2.65, 0.624, -0.091),
        (2.68, 0.603, -0.098), (2.735, 0.615, -0.105), (2.78, 0.587, -0.092),
        (2.81, 0.529, -0.085), (2.83, 0.408, -0.078),
    ], wrap, 48)

    # The free end falls forward as she leans. Carry the woven border
    # and short fringe on the same twisted, fluted strip.
    def drape(t, across, thickness):
        bend = math.sin(math.pi * t)
        w = (0.171 + 0.086 * smooth(0, 0.75, t)) * across
        twist = 0.19 + 0.68 * smooth(0.17, 0.91, t)
        x = -0.68 - 0.54*t - 0.111*bend + 0.044 * math.sin(2*math.pi*t)
        x += w * math.sin(twist) + thickness + 0.021 * math.cos(5*across + t)
        y = 2.24 - 0.839*t - w * 0.29 + 0.038*across*across
        z = 0.16 + 0.113*bend + w * math.cos(twist) - 0.46*thickness
        return x, y, z

    def tail(row, a):
        t, scale = row
        p = drape(t, scale * math.sin(a), 0.059 * scale * math.cos(a))
        return p, (a / TAU, t)

    sweep(scarf, [(j / 16, 1) for j in range(16)] + [(0.984, 1), (1, 0.96)], tail, 24)
    for t, width in [(0.712, 0.026), (0.794, 0.061)]:
        sweep(zipper, [(t, 0.96), (t + 0.005, 1.045),
                       (t + width, 1.045), (t + width + 0.005, 0.96)], tail, 24)
    for i in range(-3, 4):
        length = 0.107 + 0.018 * math.cos(4*i)
        loft(scarf, [(*drape(0.977 + t*length, i * (0.254 + 0.018*t), 0), r, r)
                     for t, r in [(0, 0.024), (0.72, 0.022), (1, 0.014)]], segments=8)
    zipper.build("Zip")
    scarf.build("Scarf")

    pants, boots = Surface(), Surface()
    for side in (-1, 1):
        # Cloth rounds the kneecap, with a fold where the calf meets the thigh.
        # The nearer knee sits a little farther back. Floor y = -1.18.
        rows = [
            (-2.31, -0.69, 0.07, 0.09), (-2.27, -0.68, 0.21, 0.20), (-2.17, -0.66, 0.35, 0.32),
            (-2.03, -0.65, 0.46, 0.40), (-1.90, -0.62, 0.51, 0.43), (-1.67, -0.55, 0.53, 0.42),
            (-1.40, -0.41, 0.49, 0.40), (-1.29, -0.38, 0.51, 0.43), (-1.18, -0.33, 0.45, 0.42),
            (-0.80, -0.19, 0.49, 0.47), (-0.46, -0.04, 0.51, 0.52), (0, 0, 0.55, 0.53),
            (0.28, -0.01, 0.48, 0.44), (0.46, -0.04, 0.32, 0.34), (0.54, -0.04, 0.10, 0.11),
        ]
        loft(pants, [(x * (1 - 0.038 * side), y, side * (0.50 - 0.11 * x), r, w)
                     for x, y, r, w in rows], True, 32, 0.013)
        loft(pants, [(x, y, side * (0.54 - 0.08 * x), r, r * 1.05) for x, y, r in [
            (-1.99, -0.75, 0.26), (-1.80, -0.79, 0.39), (-1.43, -0.78, 0.41),
            (-1.03, -0.77, 0.37), (-0.84, -0.74, 0.39), (-0.67, -0.71, 0.32),
            (-0.56, -0.70, 0.35), (-0.38, -0.69, 0.31), (-0.16, -0.67, 0.26)]], True, 28, 0.013)
        # Weight on the heels, toes tucked under and a rubber sole at the back.
        for profile in [
            [(-0.54, 0.32), (-0.49, 0.36), (-0.42, 0.37), (-0.35, 0.33), (0.13, 0.31)],
            [(0.03, 0.28), (0.17, 0.35), (0.27, 0.34), (0.42, 0.25), (0.53, 0.09)],
        ]:
            loft(boots, [(x, -0.69, side * 0.56, r, r) for x, r in profile], True, 24)
        loft(boots, [(x, y, side * 0.56, r, w) for x, y, r, w in [
            (0.35, -1.18, 0.20, 0.19), (0.38, -1.13, 0.30, 0.31), (0.40, -1.02, 0.32, 0.35),
            (0.42, -0.91, 0.27, 0.34), (0.43, -0.74, 0.29, 0.32), (0.41, -0.40, 0.35, 0.30),
            (0.43, -0.23, 0.33, 0.31), (0.48, -0.12, 0.28, 0.27), (0.48, -0.07, 0.18, 0.21)]], segments=24)
        loft(boots, [(0.745, y, side * 0.56, r, w) for y, r, w in [
            (-1.15, 0.04, 0.21), (-1.07, 0.087, 0.34), (-0.88, 0.088, 0.34),
            (-0.66, 0.046, 0.27), (-0.53, 0.095, 0.31), (-0.16, 0.102, 0.32), (-0.09, 0.05, 0.22)]], segments=20)
    pants.build("Trousers")
    boots.build("Boot")
    head()


def bake(ob, surfaces=None):
    """Bake the same subdivision in all poses and fit the nail plates before export."""
    dep = bpy.context.evaluated_depsgraph_get()
    keys = ob.data.shape_keys.key_blocks
    meshes = {}
    for key in keys:
        for k in list(keys)[1:]:
            k.value = float(key == k)
        dep.update()
        me = bpy.data.meshes.new_from_object(ob.evaluated_get(dep))
        if surfaces:
            fit_nails(me, surfaces[key.name])
        meshes[key.name] = me
    name = ob.name
    cage = ob.data
    bpy.data.objects.remove(ob, do_unlink=True)
    bpy.data.meshes.remove(cage)
    meshes["Grip"].name = name
    ob = node(name, (0, 0, 0), mesh=meshes["Grip"])
    ob.shape_key_add(name="Grip")
    for label in meshes:
        if label == "Grip":
            continue
        key = ob.shape_key_add(name=label)
        key.value = 0.0
        for v, p in zip(key.data, meshes[label].vertices):
            v.co = p.co
    return meshes


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    base = None
    poses = hand(GRIP), hand(OPEN, opened=True), hand(RELEASE), warming_hand(1), warming_hand(0)
    for name, grip, opened, release, rest, warm in zip(("Skin", "Nail"), *poses):
        base = bake(grip.build(name, Open=opened, Release=release, Rest=rest, Warm=warm), base)
    sleeve()
    kneeling()
    bpy.ops.export_scene.gltf(
        filepath=OUT_GLB,
        export_format="GLB",
        export_yup=True,
        export_cameras=False,
        export_lights=False,
        export_animations=False,
        export_morph=True,
        export_vertex_color="ACTIVE",
        export_morph_normal=True,
    )


if __name__ == "__main__":
    main()
