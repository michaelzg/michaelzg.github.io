"""Golden Brown. Model in the local frame of the toast: up is y, x leads to the camper.
Run with blender -b --factory-startup --python _source/blender/toast.py.
Only toast.glb is written. The grip and pinching poses leave camper.glb untouched.
"""
import math
import os
import random
import sys

import bpy
from mathutils import Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import camper
from camper import Surface, TAU, smooth

OUT = os.path.normpath(os.path.join(HERE, "..", "..", "toast.glb"))


def hands():
    # The sleeve is cut on the same pattern as for the log, now with the
    # forearm running along the handle. The thumb wraps opposite the fingers.
    camper.WRIST = Vector((0.59, 0.23, -0.11))
    camper.ALONG = Vector((1, 0, 0))
    camper.UP = Vector((0, 1, 0))
    camper.FRONT = Vector((0, 0, 1))
    grip = []
    for i in range(4):
        x = -0.253 + 0.17 * i
        grip.append([
            (x - 0.032, 0.209 - 0.014*i, -0.040 + 0.046*i),
            (x - 0.034, 0.038 - 0.032*i, 0.199 - 0.010*i),
            (x - 0.020, -0.156, 0.119 - 0.014*i),
            (x + 0.003, -0.181 + 0.011*i, -0.050 + 0.018*i),
            (x + 0.029, -0.131 + 0.008*i, -0.109 + 0.022*i),
        ])
    grip.append([(0.31, 0.26, -0.304), (0.103, 0.15, -0.22), (-0.09, 0.031, -0.21),
                 (-0.24, -0.038, -0.206), (-0.311, -0.05, -0.198)])
    # Flat palm under the board and fingers under the overhanging crust.
    palm, pinch = [], []
    for i in range(4):
        z = -0.325 + 0.166*i
        tip = [-0.66, -0.74, -0.67, -0.49][i]
        palm.append([(-0.068, 0.17, z), (-0.36, 0.149, z), (tip + 0.17, 0.125, z),
                     (tip + 0.057, 0.114, z), (tip, 0.09, z)])
        pinch.append([(-0.04, 0.048, z), (-0.319, -0.086, z), (tip + 0.17, -0.211, z),
                      (tip + 0.06, -0.188, z), (tip, -0.169, z)])
    palm.append([(0.32, 0.19, -0.356), (0.191, 0.098, -0.464), (0.102, -0.063, -0.459),
                 (-0.014, -0.151, -0.316), (-0.089, -0.121, -0.216)])
    pinch.append([(0.28, 0.18, -0.355), (0.055, 0.221, -0.379), (-0.221, 0.243, -0.338),
                  (-0.478, 0.202, -0.250), (-0.581, 0.169, -0.189)])
    camper.OPEN = palm
    # Both secondary poses have extended fingers, with nails toward the back.
    rest = camper.hand(palm)
    camper.OPEN = pinch
    lift = camper.hand(pinch)
    base = None
    for name, a, b, c in zip(("Skin", "Nail"), camper.hand(grip), rest, lift):
        base = camper.bake(a.build(name, Open=b, Release=c), base)
    camper.sleeve()


def outline(points, samples):
    """Catmull-Rom through the baker's uneven crown and the flat oven floor."""
    ring = []
    for j in range(len(points)):
        a, b, c, d = [Vector(points[(j+k) % len(points)]) for k in (-1, 0, 1, 2)]
        for i in range(samples):
            t = i / samples
            ring.append(b + (c-a + (2*a - 5*b + 4*c - d + (3*b - a - 3*c + d)*t)*t)*(t*0.5))
    return ring


def bread():
    edge = outline([
        (-0.66, 0.462), (-0.739, 0.226), (-0.764, -0.108), (-0.675, -0.286),
        (-0.573, -0.433), (-0.339, -0.574), (-0.148, -0.521), (0.042, -0.643),
        (0.31, -0.64), (0.594, -0.516), (0.736, -0.341), (0.717, -0.104),
        (0.698, 0.125), (0.67, 0.407), (0.502, 0.509), (0.13, 0.522),
        (-0.15, 0.51), (-0.448, 0.53),
    ], 8)
    surf = Surface()
    rng = random.Random(732)
    last = None
    for side in (-1, 1):
        # Each face is cut through a different part of the loaf. Give the
        # open cells real cavities and a lifted lip where the knife pulled.
        pockets = []
        for i in range(66):
            x, z = rng.uniform(-0.68, 0.68), rng.uniform(-0.50, 0.46)
            r = rng.uniform(0.023, 0.075) * (1.28 if i < 11 else 1)
            shear = rng.uniform(-0.53, 0.53)
            pockets.append((x, z, 1/r, 1/(r*rng.uniform(0.43, 1.14)), shear))
        prev = [surf.point((0, 0.124*side, 0))]*len(edge)
        for j in range(1, 49):
            t = j/48
            row = []
            for k, (ex, ez) in enumerate(edge):
                x, z = ex*t, ez*t
                n = noise.noise(Vector((x*21, z*26, side*3.9)))
                d = min(((x - u + shear*(z-v))*a)**2 + ((z-v)*b)**2
                        for u, v, a, b, shear in pockets)
                f = (math.sqrt(d) + 0.33*n)
                hollow = smooth(1.14, 0.44, f) * smooth(0.94, 0.81, t)
                rim = smooth(0.47, 0, abs(f-1.12))
                h = 0.124 + 0.012*n + 0.005*rim - 0.049*hollow
                h -= 0.016*smooth(0.96, 1, t)
                row.append(surf.point((x, side*h, z), (t, hollow)))
            if j == 1:
                surf.faces.extend((prev[k], row[k-1], row[k]) for k in range(len(row)))
            else:
                surf.bridge(prev, row)
            prev = row
        if last:
            for y in [-0.087, -0.05, -0.022, 0.006, 0.033, 0.065, 0.092]:
                row = []
                for x, z in edge:
                    n = noise.noise(Vector((x*12, z*12, y*7)))
                    bulge = 1.011 + n*0.025 + 0.007*math.cos(y*18)
                    row.append(surf.point((x*bulge, y, z*bulge), (1.04, 0)))
                surf.bridge(last, row)
                last = row
            surf.bridge(last, prev)
        last = prev
    surf.build("Bread")


def board():
    edge = outline([
        (-0.98, 0.53), (-0.997, -0.442), (-0.945, -0.668), (-0.804, -0.738),
        (-0.15, -0.752), (0.208, -0.729), (0.361, -0.563), (0.377, 0.206),
        (0.441, 0.343), (0.892, 0.394), (1.112, 0.444), (1.127, 0.658),
        (0.995, 0.755), (0.433, 0.726), (-0.22, 0.746), (-0.817, 0.726),
    ], 5)
    s = Surface()
    row = None
    for y, trim in [(-0.134, 0.031), (-0.131, 0.014), (-0.112, 0), (-0.021, 0), (-0.007, 0.009), (0, 0.023)]:
        new = []
        for k, p in enumerate(edge):
            dx, dz = (edge[(k+1) % len(edge)] - edge[k-1]).normalized()
            new.append(s.point((p.x - dz*trim, y, p.y + dx*trim)))
        if row is not None:
            s.bridge(row, new)
        else:
            s.faces.append(tuple(new))
        row = new
    s.faces.append(tuple(row))
    s.build("Board")


def lathe(s, rows, material, seg=20):
    """Sections along the utensil: x, radii, optional centre offsets in y and z."""
    prev = None
    for x, ry, rz, *offset in rows:
        y, z = offset or (0, 0)
        row = [s.point((x, y + ry*math.cos(i*TAU/seg), z + rz*math.sin(i*TAU/seg)),
                       (material, 0)) for i in range(seg)]
        if prev:
            s.bridge(prev, row)
        else:
            s.faces.append(tuple(row))
        prev = row
    s.faces.append(tuple(row))


def utensils():
    # A hand-carved spindle, brass ferrules, blued steel, two hammered tines.
    for fork in (True, False):
        s = Surface()
        at = 2.02 if fork else 1.16
        lathe(s, [(at+x, r, r) for x, r in [
            (-0.53, 0.078), (-0.48, 0.111), (-0.457, 0.113), (-0.402, 0.093),
            (-0.32, 0.097), (-0.064, 0.109), (0.22, 0.098), (0.363, 0.102),
            (0.398, 0.094), (0.422, 0.07), (0.429, 0.014),
        ]], 0)
        for x, r, length in [(-0.551, 0.088, 0.046), (-0.457, 0.114, 0.016), (0.346, 0.105, 0.024)]:
            lathe(s, [(at+x+u, r, r) for u in (0, length)], 1)
        if fork:
            lathe(s, [(1.029, 0.024, 0.054), (1.078, 0.037, 0.051), (1.151, 0.032, 0.032),
                      (1.447, 0.044, 0.044), (1.501, 0.063, 0.063)], 2)
            for sign in [-1, 1]:
                lathe(s, [(x, r, r, 0, z*sign) for x, r, z in [
                    (-0.385, 0.002, 0.191), (-0.302, 0.017, 0.191), (0.776, 0.019, 0.197),
                    (0.861, 0.022, 0.194), (0.919, 0.024, 0.175), (0.976, 0.025, 0.128),
                    (1.039, 0.026, 0.047), (1.086, 0.027, 0.021),
                ]], 2)
        else:
            lathe(s, [
                (-0.242, 0.006, 0.016), (-0.213, 0.012, 0.073), (-0.156, 0.013, 0.108),
                (-0.064, 0.015, 0.118), (0.246, 0.018, 0.099), (0.432, 0.02, 0.068),
                (0.541, 0.035, 0.043), (0.625, 0.059, 0.046),
            ], 2, 32)
        s.build("Fork" if fork else "Knife")


def butter():
    # A thin, fluted shaving wound in a scroll. The underside just touches
    # the toast, with the last fold still resting against the blade.
    surf = Surface()
    prev = None
    for i in range(58):
        t = i / 57
        a = -math.pi*0.49 + t*TAU*1.16
        r = 0.147 - 0.123*t
        row = []
        for j in range(56):
            u = j if j < 28 else 55-j
            z = (u/27 - 0.5)*0.359
            d = (0.025 if j < 28 else -0.025) + 0.003*math.sin(270*z)
            d *= 0.8 + 0.2*math.sin(t*math.pi)
            radius = r + d + 0.008*math.sin(z*17 + t*3)
            p = (radius*math.cos(a), 0.166 + radius*math.sin(a), z + 0.013*math.sin(a))
            row.append(surf.point(p, (t, z)))
        if prev:
            surf.bridge(prev, row)
        else:
            surf.faces.append(tuple(row))
        prev = row
    surf.faces.append(tuple(row))
    surf.build("Butter")


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    hands()
    bread()
    board()
    utensils()
    butter()
    bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_yup=True, export_cameras=False,
                              export_lights=False, export_animations=False, export_morph=True, export_morph_normal=True)
