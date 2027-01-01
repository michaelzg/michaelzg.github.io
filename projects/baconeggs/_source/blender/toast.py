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

OUT = os.path.normpath(os.path.join(HERE, "..", "models", "toast.glb"))


def hands():
    # Keep the same wrist seam for all five poses. Each digit runs from
    # the knuckle through two joints and the pad to the end of the nail.
    camper.WRIST = Vector((0.535, 0.206, -0.116))
    camper.ALONG = Vector((1, 0, 0))
    camper.UP = Vector((0, 1, 0))
    camper.FRONT = Vector((0, 0, 1))

    # The handle crosses the palm on a diagonal. Hook the index over
    # the ferrule, wrap the middle fingers and tuck the little finger in.
    grip = [
        [(-0.248, 0.206, -0.053), (-0.317, 0.089, 0.181), (-0.314, -0.110, 0.148),
         (-0.254, -0.181, 0.026), (-0.227, -0.173, -0.042)],
        [(-0.106, 0.212, 0.052), (-0.136, 0.010, 0.204), (-0.119, -0.158, 0.102),
         (-0.068, -0.176, -0.046), (-0.046, -0.125, -0.111)],
        [(0.055, 0.184, 0.125), (0.033, -0.045, 0.190), (0.055, -0.179, 0.068),
         (0.094, -0.157, -0.066), (0.104, -0.115, -0.116)],
        [(0.211, 0.133, 0.158), (0.189, -0.071, 0.171), (0.210, -0.170, 0.061),
         (0.235, -0.156, -0.043), (0.240, -0.123, -0.085)],
        [(0.279, 0.205, -0.324), (0.096, 0.115, -0.245), (-0.140, 0.043, -0.209),
         (-0.272, 0.040, -0.171), (-0.348, 0.059, -0.113)],
    ]

    # The wrist angles in from the near corner. Cup the fingers under
    # the board and turn the thumb over its edge, clear of the toast.
    palm = [
        [(-0.095, 0.159, -0.231), (-0.339, 0.132, -0.210), (-0.518, 0.082, -0.176),
         (-0.611, 0.059, -0.141), (-0.668, 0.057, -0.128)],
        [(-0.143, 0.167, -0.066), (-0.437, 0.126, -0.008), (-0.601, 0.074, 0.054),
         (-0.712, 0.052, 0.093), (-0.762, 0.058, 0.117)],
        [(-0.103, 0.190, 0.109), (-0.388, 0.139, 0.188), (-0.536, 0.078, 0.267),
         (-0.623, 0.052, 0.322), (-0.674, 0.065, 0.353)],
        [(-0.036, 0.186, 0.254), (-0.242, 0.118, 0.339), (-0.356, 0.064, 0.432),
         (-0.397, 0.053, 0.509), (-0.422, 0.064, 0.547)],
        [(0.318, 0.151, -0.333), (0.239, -0.021, -0.416), (0.114, -0.193, -0.433),
         (-0.052, -0.268, -0.379), (-0.132, -0.254, -0.329)],
    ]

    # Pick up the crust with thumb and first two fingers. The free
    # fingers fall back toward the palm rather than spearing the toast.
    pinch = [
        [(-0.108, 0.081, -0.207), (-0.248, -0.090, -0.130), (-0.391, -0.176, -0.089),
         (-0.519, -0.184, -0.074), (-0.578, -0.161, -0.069)],
        [(-0.078, 0.098, -0.031), (-0.193, -0.119, 0.057), (-0.361, -0.196, 0.099),
         (-0.494, -0.183, 0.128), (-0.566, -0.152, 0.131)],
        [(0.020, 0.095, 0.113), (-0.044, -0.113, 0.215), (0.044, -0.230, 0.189),
         (0.147, -0.224, 0.117), (0.178, -0.188, 0.082)],
        [(0.118, 0.091, 0.222), (0.085, -0.078, 0.314), (0.146, -0.185, 0.284),
         (0.231, -0.173, 0.203), (0.257, -0.138, 0.175)],
        [(0.269, 0.203, -0.355), (0.066, 0.235, -0.341), (-0.183, 0.268, -0.290),
         (-0.401, 0.208, -0.187), (-0.512, 0.149, -0.133)],
    ]
    # The forefinger rests along the ferrule when spreading butter.
    guided = list(grip)
    guided[0] = [(-0.248, 0.206, -0.053), (-0.427, 0.199, 0.018), (-0.541, 0.162, 0.027),
                 (-0.609, 0.128, 0.022), (-0.658, 0.103, 0.018)]
    guided[4] = [(0.279, 0.205, -0.324), (0.041, 0.143, -0.237), (-0.199, 0.067, -0.191),
                 (-0.351, 0.017, -0.173), (-0.419, 0.008, -0.139)]
    guide = camper.hand(guided, index_back=[(0, 1, -0.1)] * 5)

    # Before lift the fingertips land on the board beside the slice.
    # They can only reach the underside when the edge starts to rise.
    touch = [
        [(-0.064, 0.157, -0.202), (-0.216, 0.060, -0.143), (-0.274, -0.029, -0.106),
         (-0.299, -0.056, -0.096), (-0.342, -0.058, -0.084)],
        [(-0.039, 0.188, -0.028), (-0.168, 0.078, 0.055), (-0.247, -0.024, 0.095),
         (-0.299, -0.059, 0.115), (-0.334, -0.045, 0.123)],
        [(0.029, 0.196, 0.135), (-0.049, 0.068, 0.237), (-0.024, -0.038, 0.215),
         (0.056, -0.052, 0.153), (0.106, -0.021, 0.126)],
        [(0.129, 0.177, 0.251), (0.096, 0.047, 0.327), (0.126, -0.027, 0.275),
         (0.197, -0.009, 0.214), (0.223, 0.028, 0.192)],
        pinch[4],
    ]
    reach = camper.hand(touch, opened=True)
    rest = camper.hand(palm, opened=True, thumb_back=[
        (0, 0.1, -1), (0, -0.2, -1), (0, -0.66, -1), (0, -1, -0.51), (0, -1, -0.25)
    ])
    lift = camper.hand(pinch, opened=True)
    base = None
    for name, fist, board, raised, knife, crust in zip(("Skin", "Nail"), camper.hand(grip), rest, lift, guide, reach):
        base = camper.bake(fist.build(name, Open=board, Release=raised, Guide=knife, Touch=crust), base)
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
    # A solid slab with quarter-round corners and a small eased edge.
    # Inset each ring from the same centres so the bevel stays even.
    slab = Surface()
    row = None
    for y, inset in [(-0.17, 0.033), (-0.164, 0.016), (-0.143, 0), (-0.032, 0),
                     (-0.014, 0.006), (-0.004, 0.018), (0, 0.032)]:
        new = []
        for i, (cx, cz) in enumerate([(0.871, 0.602), (-0.764, 0.602),
                                       (-0.764, -0.658), (0.871, -0.658)]):
            for j in range(9):
                a = (i + j / 8) * TAU / 4
                r = 0.166 - inset
                new.append(slab.point((cx + r * math.cos(a), y, cz + r * math.sin(a))))
        if row:
            slab.bridge(row, new)
        else:
            slab.faces.append(tuple(new))
        row = new
    slab.faces.append(tuple(row))
    slab.build("Board")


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
