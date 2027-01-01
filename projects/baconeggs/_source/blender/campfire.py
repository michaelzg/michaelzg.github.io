"""Model the campfire and breakfast: split logs, coals, stones, the skillet, the bacon and the eggs. The paint
is drawn by the renderer's shaders, so there are no textures: UVs carry what those shaders need instead of
image coordinates.

Run from the projects/baconeggs/ folder. It writes _source/blender/campfire.blend and _source/models/campfire.glb:

    blender -b --factory-startup --python _source/blender/campfire.py

Written in the renderer's space (x right, y up, z toward the viewer) and turned into Blender's Z-up space on
the way in. The fire spirit isn't a mesh: only the two empties that carry its body are here.
"""
import math
import os
import random

import bmesh
import bpy
from mathutils import Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__))
OUT_BLEND = os.path.join(HERE, "campfire.blend")
OUT_GLB = os.path.normpath(os.path.join(HERE, "..", "models", "campfire.glb"))
TAU = math.tau

PAN_Y = 0.94
GROUND = -0.67
# centre x, y, z, heading, half length, radius, how far the split face rolls toward the viewer, seed
LOGS = [
    (0.10, -0.535, 0.665, 0.045, 1.78, 0.385, 0.30, 1.0),
    (-0.08, -0.520, -0.640, -0.075, 1.62, 0.400, 0.16, 5.0),
]
# centre x, z on the pan floor, heading, half length, half width, lift, seed
BACON = [
    (-0.330, 0.020, 0.36, 0.500, 0.150, 0.012, 1.0),
    (-0.265, -0.262, 0.31, 0.530, 0.146, 0.034, 2.0),
    (-0.150, -0.535, 0.27, 0.440, 0.140, 0.052, 3.0),
]
# centre x, z, outline radius, yolk offset x, z, yolk radius, heading, seed
EGGS = [
    (0.125, 0.420, 0.355, -0.015, -0.020, 0.150, 0.3, 1.0),
    (0.520, 0.055, 0.325, 0.020, 0.010, 0.146, 1.9, 2.4),
    (0.395, -0.365, 0.300, -0.020, 0.015, 0.142, 4.0, 4.1),
]


def smooth(a, b, x):
    t = max(0.0, min(1.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def to_blender(v):
    return Vector((v[0], -v[2], v[1]))


def material(name):
    return bpy.data.materials.get(name) or bpy.data.materials.new(name)


def node(name, at, parent=None, heading=0.0, mesh=None):
    ob = bpy.data.objects.new(name, mesh)
    ob.location = to_blender(at)
    ob.rotation_euler = (0, 0, heading)      # about "up" in both spaces
    ob.parent = parent
    bpy.context.scene.collection.objects.link(ob)
    return ob


def mesh(name, mat, verts, faces, uvs=None, closed=True):
    """Faces may be wound either way on closed shapes: normals are worked out here."""
    me = bpy.data.meshes.new(name)
    me.from_pydata([to_blender(v) for v in verts], [], faces)
    me.materials.append(material(mat))
    if uvs:
        layer = me.uv_layers.new(name="UVMap")
        for poly in me.polygons:
            for li, vi in zip(poly.loop_indices, poly.vertices):
                layer.data[li].uv = (uvs[vi][0], 1.0 - uvs[vi][1])     # the exporter flips v back
    if closed:
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
    for poly in me.polygons:
        poly.use_smooth = True
    me.update()
    return me


def grid_faces(rows, cols, wrap_rows=False, wrap_cols=True):
    out = []
    for j in range(rows if wrap_rows else rows - 1):
        for i in range(cols if wrap_cols else cols - 1):
            a, b = j * cols + i, j * cols + (i + 1) % cols
            c, d = ((j + 1) % rows) * cols + (i + 1) % cols, ((j + 1) % rows) * cols + i
            out.append((a, b, c, d))
    return out


# ---------------------------------------------------------------- the skillet

def pan():
    """One turned section, outside then inside, with a pouring lip pinched into each side of the rim."""
    section = [
        (0.0, -0.062), (0.40, -0.062), (0.74, -0.062), (0.805, -0.058), (0.845, -0.040), (0.880, -0.006),
        (0.930, 0.060), (0.985, 0.132), (1.010, 0.158), (1.052, 0.166), (1.074, 0.180), (1.078, 0.196),
        (1.066, 0.210), (1.040, 0.214), (1.014, 0.208), (0.994, 0.190), (0.965, 0.150), (0.925, 0.092),
        (0.890, 0.040), (0.870, 0.014), (0.850, 0.003), (0.80, 0.0), (0.42, 0.0), (0.0, 0.0),
    ]
    seg = 168
    verts, faces = [], []
    ring = lambda k: 1 + k * seg
    verts.append((0.0, section[0][1], 0.0))
    for r, y in section[1:-1]:
        for i in range(seg):
            a = TAU * i / seg
            lip = 0.0
            for at in (0.42, 0.42 + math.pi):       # either side of the handle
                d = math.atan2(math.sin(a - at), math.cos(a - at))
                lip += math.exp(-(d / 0.115) ** 2)
            up = smooth(0.06, 0.19, y)
            rr = r + 0.060 * lip * up
            verts.append((rr * math.sin(a), y - 0.022 * lip * up, rr * math.cos(a)))
    top = len(verts)
    verts.append((0.0, section[-1][1], 0.0))
    rings = len(section) - 2
    for i in range(seg):
        faces.append((0, ring(0) + i, ring(0) + (i + 1) % seg))
        faces.append((top, ring(rings - 1) + (i + 1) % seg, ring(rings - 1) + i))
    faces += [tuple(1 + v for v in f) for f in grid_faces(rings, seg)]
    return mesh("Pan", "M_Iron", verts, faces)


def handle():
    """A cast bar: narrow at the neck, swelling to the grip, with a hanging eye cut through the end."""
    away = Vector((-0.94, 0.0, 0.34)).normalized()
    side = Vector((away.z, 0, -away.x))
    stations = 44
    verts, sides = [], 28
    for j in range(stations):
        t = j / (stations - 1)
        s = 0.965 + 1.42 * t
        y = 0.120 + 0.20 * t - 0.055 * t * t + 0.03 * smooth(0.0, 0.25, t)
        wide = 0.150 * (1 - smooth(0.0, 0.17, t)) + 0.066 + 0.040 * smooth(0.18, 0.80, t)
        thick = 0.036 + 0.010 * math.sin(math.pi * t)
        end = max(1 - max((t - 0.90) / 0.10, 0) ** 2, 0.0) ** 0.5
        wide, thick = max(wide * end, 0.002), max(thick * (0.25 + 0.75 * end), 0.002)
        for i in range(sides):
            a = TAU * i / sides
            c, n = math.cos(a), math.sin(a)
            squircle = lambda v: math.copysign(abs(v) ** 0.62, v)
            ridge = 0.010 * math.exp(-(squircle(c) / 0.34) ** 2) * (1 if n > 0 else 0) * smooth(0.12, 0.3, t) * (1 - smooth(0.72, 0.84, t))
            p = away * s + side * (squircle(c) * wide) + Vector((0, y + squircle(n) * thick - ridge, 0))
            verts.append(tuple(p))
    faces = grid_faces(stations, sides)
    faces += [tuple(range(sides)), tuple(range((stations - 1) * sides, stations * sides))]
    ob = node("CutHandle", (0, 0, 0), mesh=mesh("Handle", "M_Iron", verts, faces))
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=40, radius1=0.050, radius2=0.050, depth=0.6)
    bmesh.ops.scale(bm, vec=(1.75, 1.0, 1.0), verts=bm.verts)
    c = bpy.data.meshes.new("Eye")
    bm.to_mesh(c)
    bm.free()
    eye = bpy.data.objects.new("Eye", c)
    eye.location = to_blender(tuple(away * 2.21 + Vector((0, 0.26, 0))))
    eye.rotation_euler = (0, 0, math.atan2(-away.z, away.x))
    bpy.context.scene.collection.objects.link(eye)
    cut = ob.modifiers.new("cut", "BOOLEAN")
    cut.object, cut.operation, cut.solver = eye, "DIFFERENCE", "EXACT"
    soft = ob.modifiers.new("soft", "BEVEL")
    soft.width, soft.segments, soft.limit_method, soft.angle_limit = 0.010, 3, "ANGLE", math.radians(50)
    ob.modifiers.new("shade", "WEIGHTED_NORMAL")
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    me.name = "PanHandle"
    me.materials.clear()
    me.materials.append(material("M_Iron"))
    for poly in me.polygons:
        poly.use_smooth = True
        poly.material_index = 0
    for o in (ob, eye):
        bpy.data.objects.remove(o)
    return me


# ---------------------------------------------------------------- the fire's bed

def log(k, hl, radius, roll, seed):
    """Split firewood: bark round the back, a riven face on top, ragged sawn ends. The pith stays on local x,
    so growth rings are circles about that axis."""
    stations, seg = 96, 72
    verts, kinds = [], []
    n3 = lambda *a: noise.noise(Vector(a))
    for j in range(stations):
        x = -hl + 2 * hl * j / (stations - 1)
        bend = (0.035 * math.sin(1.1 * x + seed), 0.045 * math.sin(0.8 * x + seed * 2))
        for i in range(seg):
            a = TAU * i / seg
            r = radius * (1 + 0.055 * n3(x * 0.9, math.cos(a) * 1.3 + seed, math.sin(a) * 1.3)
                          + 0.035 * n3(x * 2.2, math.cos(a) * 5 + seed, math.sin(a) * 5))
            r += radius * 0.16 * math.exp(-((x - 0.95 * (1 if k == 1 else -1)) / 0.17) ** 2) * max(math.cos(a - 0.9), 0) ** 4   # a knot
            y, z = r * math.cos(a), r * math.sin(a)
            # the riven face: a tilted plane, stepped where the grain tore
            u, w = y * math.cos(roll) + z * math.sin(roll), -y * math.sin(roll) + z * math.cos(roll)
            face = radius * (0.50 + 0.09 * n3(x * 0.55, w * 2.2, seed) + 0.045 * n3(x * 1.4, w * 9.0, seed + 3)
                             + 0.05 * math.floor(2.2 * n3(x * 0.35, w * 4.0, seed + 7)) * 0.5)
            split = u > face
            if split:
                u = face
            y, z = u * math.cos(roll) - w * math.sin(roll), u * math.sin(roll) + w * math.cos(roll)
            edge = abs(x) / hl
            saw = 0.030 * n3(y * 6, z * 6, seed + x) * smooth(0.97, 1.0, edge) * (1 if x > 0 else -1)
            verts.append((x + saw, y + bend[0], z + bend[1]))
            kinds.append(split)
    faces = grid_faces(stations, seg)
    mats = [1 if sum(kinds[v] for v in f) >= 3 else 0 for f in faces]
    for j, turn in ((0, 1), (stations - 1, -1)):          # sawn ends, in rings so the rim can chip
        rim = [j * seg + i for i in range(seg)]
        mid = [sum(verts[v][c] for v in rim) / seg for c in range(3)]
        prev = rim
        for f in (0.93, 0.6, 0.3):
            ring = []
            for v in rim:
                p = [mid[c] + (verts[v][c] - mid[c]) * f for c in range(3)]
                p[0] += (0.012 if f > 0.9 else 0.02 * n3(p[1] * 5, p[2] * 5, seed)) * -turn
                ring.append(len(verts))
                verts.append(tuple(p))
            faces += [(prev[i], prev[(i + 1) % seg], ring[(i + 1) % seg], ring[i]) for i in range(seg)]
            mats += [2] * seg
            prev = ring
        verts.append((mid[0] - 0.01 * turn, mid[1], mid[2]))
        faces += [(prev[i], prev[(i + 1) % seg], len(verts) - 1) for i in range(seg)]
        mats += [2] * seg
    me = mesh(f"Log{k}", "M_Bark", verts, faces)
    me.materials.append(material("M_Split"))
    me.materials.append(material("M_End"))
    for poly, m in zip(me.polygons, mats):
        poly.material_index = m
    # keep the arris between bark, split face and ends crisp
    bm = bmesh.new()
    bm.from_mesh(me)
    sharp = [e for e in bm.edges if len({f.material_index for f in e.link_faces}) > 1]
    bmesh.ops.split_edges(bm, edges=sharp)
    bm.to_mesh(me)
    bm.free()
    return me


def rock(name, mat, size, seed, facets=0.22, detail=3):
    """A lump with broad facets: noise pushed flat in steps."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1.0)
    rng = random.Random(seed)
    planes = [(Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1))).normalized(), rng.uniform(0.62, 0.92)) for _ in range(13)]
    verts, faces = [], []
    for v in bm.verts:
        p = v.co.copy()
        for n, d in planes:
            over = p.dot(n) - d
            if over > 0:
                p -= n * over * (1 - facets * 0.4)
        p *= 1 + 0.05 * noise.noise(p * 2.7 + Vector((seed, 0, 0)))
        verts.append((p.x * size[0], p.y * size[1], p.z * size[2]))
    for f in bm.faces:
        faces.append(tuple(v.index for v in f.verts))
    bm.free()
    return mesh(name, mat, verts, faces)


def stick(name, points, r0, r1, seed):
    """Kindling: a crooked twig with a snapped end."""
    sides, verts = 12, []
    n = 26
    path = []
    for j in range(n):
        t = j / (n - 1) * (len(points) - 1)
        i = min(int(t), len(points) - 2)
        a, b = Vector(points[i]), Vector(points[i + 1])
        p = a.lerp(b, t - i)
        path.append(p + Vector((0, 0.018 * noise.noise(Vector((t * 2.3, seed, 0))), 0.022 * noise.noise(Vector((t * 2.0, seed, 5))))))
    for j, p in enumerate(path):
        d = (path[min(j + 1, n - 1)] - path[max(j - 1, 0)]).normalized()
        side = d.cross(Vector((0, 1, 0))).normalized()
        up = side.cross(d)
        r = r0 + (r1 - r0) * j / (n - 1)
        for i in range(sides):
            a = TAU * i / sides
            rr = r * (1 + 0.16 * noise.noise(Vector((j * 0.6, math.cos(a) * 1.5, seed + math.sin(a) * 1.5))))
            verts.append(tuple(p + (side * math.cos(a) + up * math.sin(a)) * rr))
    faces = grid_faces(n, sides) + [tuple(range(sides)), tuple(range((n - 1) * sides, n * sides))]
    return mesh(name, "M_Bark", verts, faces)


# ---------------------------------------------------------------- bacon

def bacon(k, hl, hw, seed):
    """A rasher that has shrunk as it fried: deep ruffles, frilled edges, ends lifting off the iron.
    uv = along, across."""
    stations, across = 170, 17
    verts, uvs = [], []

    def surface(x, v):
        u = x / hl
        phase = 15.5 * x + 1.15 * math.sin(2.6 * x + seed * 1.7) + 0.55 * v * math.sin(3.3 * x + seed)
        deep = 0.036 + 0.026 * (0.5 + 0.5 * math.sin(4.1 * x + seed * 2.3))
        y = deep * (0.5 + 0.5 * math.sin(phase)) ** 0.8
        frill = 0.024 * abs(v) ** 2.6 * math.sin(phase * 1.9 + seed + (1.4 if v > 0 else 0.0))
        curl = 0.034 * abs(v) ** 3.0 + 0.060 * abs(u) ** 6
        w = hw * (1.0 + 0.075 * math.sin(5.3 * x + seed * 3.1) + 0.045 * math.sin(phase + 0.8)) * (1 - 0.16 * abs(u) ** 9)
        z = v * w + 0.018 * math.sin(3.7 * x + seed * 1.3) - 0.010 * math.cos(phase) * v
        ragged = 0.022 * math.sin(v * 4.1 + seed * 2.0) * abs(u) ** 5 * (1 if u > 0 else -1)
        return Vector((x + ragged, y + frill + curl, z))

    for j in range(stations):
        x = -hl + 2 * hl * j / (stations - 1)
        tip = min(1.0, (1 - abs(x) / hl) * 26 + 0.25)           # the slice thins out at its ends
        ring = []
        for i in range(across):
            v = -1 + 2 * i / (across - 1)
            p = surface(x, v)
            e = 0.004
            nrm = (surface(x, v + e) - surface(x, v - e)).cross(surface(x + e, v) - surface(x - e, v)).normalized()
            half = 0.0115 * (1 - 0.72 * abs(v) ** 7) * tip * (1 + 0.25 * math.sin(v * 9 + seed))
            ring.append((p, nrm, half, v))
        for p, nrm, half, v in ring:
            verts.append(tuple(p + nrm * half))
            uvs.append(((x / hl + 1) / 2, (v + 1) / 2))
        for p, nrm, half, v in reversed(ring):
            verts.append(tuple(p - nrm * half))
            uvs.append(((x / hl + 1) / 2, (v + 1) / 2))
    cols = across * 2
    faces = grid_faces(stations, cols)
    faces += [tuple(range(cols)), tuple(range((stations - 1) * cols, stations * cols))]
    return mesh(f"Bacon{k}", f"M_Bacon{k}", verts, faces, uvs)


# ---------------------------------------------------------------- eggs

def outline(a, seed):
    r = 1.0
    for n, amp, p in ((2, 0.060, 1.3), (3, 0.075, 2.1), (5, 0.050, 0.7), (7, 0.026, 3.3), (11, 0.014, 1.9), (17, 0.008, 0.4)):
        r += amp * math.sin(n * a + p * seed + n)
    return r


def egg_white(k, radius, yolk, seed):
    """Thin skirt with a crisped, lifted hem, then the thick white that stands up round the yolk.
    uv = distance out from the middle (0..1), outline radius there."""
    rings, seg = 34, 132
    verts, uvs, faces = [], [], []

    def height(t, a, x, z):
        thick = 0.66 + 0.055 * math.sin(3 * a + seed * 2.0) + 0.035 * math.sin(5 * a + seed)
        y = 0.013 + 0.012 * smooth(1.0, 0.86, t)
        y += 0.034 * smooth(thick + 0.10, thick - 0.12, t)
        d = math.hypot(x - yolk[0], z - yolk[1])
        y += 0.020 * smooth(0.30, 0.12, d)
        hem = math.exp(-((t - 0.955) / 0.045) ** 2)
        y += hem * (0.010 + 0.012 * math.sin(13 * a + seed * 3) + 0.007 * math.sin(23 * a + seed))
        y += 0.006 * math.sin(4 * a + seed) * smooth(0.5, 0.9, t)
        return max(y, 0.006)

    verts.append((0.0, height(0, 0, 0, 0), 0.0))
    uvs.append((0.0, radius))
    for j in range(1, rings + 1):
        t = 1 - (1 - j / rings) ** 1.35            # finer rows toward the hem
        for i in range(seg):
            a = TAU * i / seg
            r = radius * (1 + (outline(a, seed) - 1) * smooth(0.15, 1.0, t))
            x, z = t * r * math.cos(a), t * r * math.sin(a)
            verts.append((x, height(t, a, x, z), z))
            uvs.append((t, r))
    faces += [(0, 1 + i, 1 + (i + 1) % seg) for i in range(seg)]
    faces += [tuple(1 + v for v in f) for f in grid_faces(rings, seg)]
    base = len(verts)
    for i in range(seg):
        a = TAU * i / seg
        r = radius * outline(a, seed) * 0.985
        verts.append((r * math.cos(a), max(verts[1 + (rings - 1) * seg + i][1] - 0.010, 0.0), r * math.sin(a)))
        uvs.append((1.0, r))
    last = 1 + (rings - 1) * seg
    faces += [(last + i, last + (i + 1) % seg, base + (i + 1) % seg, base + i) for i in range(seg)]
    verts.append((0.0, 0.0, 0.0))
    uvs.append((0.9, radius))
    faces += [(len(verts) - 1, base + i, base + (i + 1) % seg) for i in range(seg)]
    return mesh(f"Egg{k}", f"M_Egg{k}", verts, faces, uvs), height


def yolk(k, r):
    """A plump dome that sags a little at its foot. uv.y = height up the dome."""
    rows, seg = 30, 64
    verts, uvs = [(0.0, 0.118, 0.0)], [(0.0, 1.0)]
    for j in range(1, rows):
        b = math.pi * 0.5 * (1 - j / (rows - 1) * 1.28)
        rr = r * (abs(math.cos(b)) ** 0.86)
        y = 0.026 + (0.092 * math.sin(b) ** 0.92 if b > 0 else 0.040 * math.sin(b))
        for i in range(seg):
            a = TAU * i / seg
            f = 1 + 0.018 * math.sin(2 * a + k) + 0.010 * math.sin(3 * a + 2 * k)
            verts.append((rr * f * math.cos(a), y, rr * f * math.sin(a)))
            uvs.append((i / seg, max(0.0, y / 0.118)))
    faces = [(0, 1 + i, 1 + (i + 1) % seg) for i in range(seg)]
    faces += [tuple(1 + v for v in f) for f in grid_faces(rows - 1, seg)]
    faces.append(tuple(range(1 + (rows - 2) * seg, 1 + (rows - 1) * seg)))
    return mesh(f"Egg{k}_Yolk", "M_Yolk", verts, faces, uvs)


def shell():
    rows, seg = 22, 32
    verts = [(0.0, 0.125, 0.0)]
    for j in range(1, rows):
        b = math.pi * j / rows
        y = math.cos(b)
        r = 0.092 * math.sin(b) * (1 - 0.13 * y)
        verts += [(r * math.cos(TAU * i / seg), y * 0.125, r * math.sin(TAU * i / seg)) for i in range(seg)]
    verts.append((0.0, -0.125, 0.0))
    faces = [(0, 1 + i, 1 + (i + 1) % seg) for i in range(seg)] + [tuple(1 + v for v in f) for f in grid_faces(rows - 1, seg)]
    end = len(verts) - 1
    faces += [(end, end - seg + i, end - seg + (i + 1) % seg) for i in range(seg)]
    return mesh("EggShell", "M_Shell", verts, faces)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    ground = [(-24, 0, 24), (24, 0, 24), (24, 0, -24), (-24, 0, -24)]
    node("Ground", (0, GROUND, 0), mesh=mesh("Ground", "M_Ground", ground, [(0, 1, 2, 3)], closed=False))
    for k, (x, y, z, turn, hl, radius, roll, seed) in enumerate(LOGS, 1):
        node(f"Log{k}", (x, y, z), None, turn, log(k, hl, radius, roll, seed))
    rng = random.Random(11)
    for k in range(17):                                      # coals heaped between the logs
        x = -1.15 + 2.3 * (k + 0.5) / 17 + rng.uniform(-0.05, 0.05)
        s = rng.uniform(0.11, 0.17)
        node(f"Coal{k + 1}", (x, GROUND + rng.uniform(0.10, 0.24), rng.uniform(-0.20, 0.24)), None, rng.uniform(0, TAU),
             rock(f"Coal{k + 1}", "M_Coal", (s * 1.25, s * 0.85, s), 40 + k, detail=2))
    for k in range(11):                                      # a ring of river stones
        a = TAU * (k + 0.35) / 11 + rng.uniform(-0.09, 0.09)
        s = rng.uniform(0.25, 0.37)
        node(f"Stone{k + 1}", (math.sin(a) * 2.45, GROUND + s * 0.20, math.cos(a) * 1.95 + 0.02), None, rng.uniform(0, TAU),
             rock(f"Stone{k + 1}", "M_Stone", (s * 1.25, s * 0.78, s), 70 + k))
    node("Twig1", (0, 0, 0), mesh=stick("Twig1", [(0.55, -0.42, 0.10), (1.35, -0.50, 0.32), (2.05, -0.60, 0.22)], 0.055, 0.030, 1))
    node("Twig2", (0, 0, 0), mesh=stick("Twig2", [(-0.60, -0.42, 0.05), (-1.40, -0.52, 0.16), (-1.98, -0.61, 0.36)], 0.048, 0.026, 2))

    root = node("SpiritRoot", (0, 0, 0))
    node("SpiritBody", (0, 0.10, 0), root)

    skillet = node("Pan", (0, PAN_Y, 0), mesh=pan())
    node("PanHandle", (0, 0, 0), skillet, mesh=handle())
    disc = [(0.0, 0.0, 0.0)] + [(0.866 * math.sin(TAU * i / 96), 0.0, 0.866 * math.cos(TAU * i / 96)) for i in range(96)]
    fan = [(0, 1 + i, 1 + (i + 1) % 96) for i in range(96)]
    node("PanOil", (0, 0.005, 0), skillet, mesh=mesh("PanOil", "M_Oil", disc, fan, closed=False))

    for k, (x, z, turn, hl, hw, lift, seed) in enumerate(BACON, 1):
        node(f"Bacon{k}", (x, 0.012 + lift, z), skillet, turn, bacon(k, hl, hw, seed))
    for k, (x, z, radius, yx, yz, yr, turn, seed) in enumerate(EGGS, 1):
        me, height = egg_white(k, radius, (yx, yz), seed)
        white = node(f"Egg{k}", (x, 0.007, z), skillet, turn, me)
        node(f"Egg{k}_Yolk", (yx, 0.040, yz), white, 0.0, yolk(k, yr))
    node("EggShell", (0, -3, 0), mesh=shell())

    bpy.ops.wm.save_as_mainfile(filepath=OUT_BLEND, compress=True)
    bpy.ops.export_scene.gltf(filepath=OUT_GLB, export_format="GLB", export_yup=True, export_cameras=False,
                              export_lights=False, export_animations=False)
    tris = sum(len(p.vertices) - 2 for m in bpy.data.meshes for p in m.polygons)
    print(f"BUILT objects={len(bpy.data.objects)} tris={tris} glb={os.path.getsize(OUT_GLB)}")


if __name__ == "__main__":
    main()
