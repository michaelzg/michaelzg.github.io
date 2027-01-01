"""The two faces at the fireside. Build with Blender -b --factory-startup --python _source/blender/pets.py.

As in raccoon.py, the nose points down +Z and the shader paints in local coordinates.
Each ear is the animal's left, about its hinge. Rust mirrors it and articulates the pair.
"""
import math
import os
import sys

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
from campfire import TAU, node  # noqa: E402
from raccoon import Tufts, ball, blend, both, cast, clumps, normals, skin  # noqa: E402

OUT = os.path.normpath(os.path.join(HERE, "..", "models", "pets.glb"))


def kitten(p):
    q = both(p)
    face = blend(
        ball(p, (0, .018, -.025), (.318, .277, .317)),
        ball(q, (.173, -.073, .015), (.171, .165, .223)),   # wide, low cheeks
        ball(p, (0, -.176, .158), (.148, .096, .138)),
        k=.065,
    )
    pads = ball(q, (.050, -.115, .275), (.078, .069, .078))
    bridge = ball(p, (0, -.056, .277), (.066, .085, .064))
    return blend(face, pads, bridge, k=.037)


def puppy(p):
    q = both(p)
    face = blend(
        ball(p, (0, .023, -.040), (.309, .281, .312)),
        ball(q, (.145, -.074, .015), (.165, .164, .227)),
        ball(q, (.129, .103, .177), (.115, .062, .070)),  # brows
        ball(p, (0, -.140, .097), (.211, .141, .216)),
        k=.062,
    )
    # The dog's stop, round flews and the sliver of lower jaw under them.
    muzzle = blend(
        ball(p, (0, -.081, .297), (.116, .095, .148)),
        ball(q, (.062, -.134, .333), (.100, .082, .115)),
        ball(p, (0, -.198, .276), (.124, .062, .134)),
        k=.039,
    )
    return blend(face, muzzle, k=.066)


def sphere(rows, sides):
    b = math.pi * (np.arange(rows) + .14) / (rows - .72)
    a = TAU * np.arange(sides) / sides
    b, a = np.meshgrid(b, a, indexing="ij")
    return np.stack([np.sin(b) * np.sin(a), np.sin(b) * np.cos(a), np.cos(b)], axis=-1), a, b


def head(name, form):
    origin = np.array([0., -.055, .117])
    rays, a, b = sphere(54, 96)
    p = cast(form, origin, rays)
    # Leave the planes under the eyes and round the nose smooth for the ink.
    length = np.clip((.194 - p[..., 2]) * 4, 0, 1)
    # Ease the tufts flat where the rings converge at the nape.
    lift = clumps(b / math.pi, a / TAU, 8, 17, 2.) * length * np.clip(3 * np.sin(b) - .08, 0, 1)
    p += (normals(form, p) * .016 - [0, 0, .014]) * lift[..., None]
    # Three triangular locks on each cheek, tapering back into the jaw.
    cat = form is kitten
    angle = np.arctan2(-rays[..., 1], np.abs(rays[..., 0]))
    for i in range(3):
        mid = (-.131 if cat else .262) + i * .262
        peak = np.clip(1 - np.abs(angle - mid) * 5, 0, 1) ** 1.45
        sweep = np.exp(-((b - 1.93 + .12 * (i % 2)) / .26) ** 2)
        tuft = peak * sweep * (.069 if cat else .025) * (.70, 1., .77)[i]
        p[..., 0] += np.sign(p[..., 0]) * tuft
        p[..., 1] += (.12 - .25 * i if cat else -.58) * tuft
        p[..., 2] -= .42 * tuft
    skull = skin(name, name, p, np.stack([b / math.pi, a / TAU], axis=-1))
    main = node(name, (0, 0, 0), mesh=skull)

    # A swept cowlick, with a smaller one on the kitten.
    out = Tufts()
    locks = []
    for x, z, length in ((-.18, .1, .083), (-.07, .22, .133), (.035, .17, .094)):
        locks.append(((x, 1., z), (.83 + x, .53 if cat else .68, -.49), length * (1 if cat else 1.15), .055))
    rays = np.array([lock[0] for lock in locks])
    rays /= np.linalg.norm(rays, axis=-1, keepdims=True)
    roots = cast(form, np.zeros(3), rays)
    for (_, way, length, width), root, normal in zip(locks, roots, normals(form, roots)):
        out.add(root - normal * .019, way, normal, length, width, .10)
    tuft = node("Locks", (0, 0, 0), mesh=out.build("Locks", name))
    bpy.context.view_layer.objects.active = main
    for ob in (main, tuft):
        ob.select_set(True)
    bpy.ops.object.join()
    main.select_set(False)


def nose(cat):
    name = "CatNose" if cat else "DogNose"
    rays, _, _ = sphere(18, 32)
    x, y, z = np.moveaxis(rays, -1, 0)
    # Round the corners of a small triangle. Indent the nostrils on either side of the groove.
    dent = np.exp(-(((np.abs(x) - .52) / .21)**2 + ((y + .05) / .28)**2))
    split = np.exp(-(x / .105)**2) * np.clip(-y * 2, 0, 1)
    width = .040 * (1 + .47 * y) if cat else .079 * (1 + .23 * y)
    cy, cz, h, depth = (-.080, .352, .026, .024) if cat else (-.063, .448, .053, .051)
    p = np.stack([x * width, cy + h * y, cz + depth * (z - (.28 * dent + .19 * split) * z.clip(0))], axis=-1)
    return skin(name, name, p, np.stack([x, y], axis=-1))


def whiskers():
    out = Tufts()
    for side in (-1, 1):
        for i, length in enumerate((.330, .361, .313)):
            out.add((side * .084, -.103 - i * .018, .330 - .004 * i),
                    (side, .235 - .185 * i, -.19 - i * .07), (0, 1, 0), length, .0065, .15)
    return out.build("CatWhiskers", "CatWhiskers")


def cat_ear():
    """A cupped triangle with a rolled rim. UV.x is signed across it, plus ten on the inside."""
    v, a = np.meshgrid(np.linspace(0, 1, 25), TAU * np.arange(40) / 40, indexing="ij")
    u, face = np.cos(a), np.sin(a)
    root = np.clip(1 - v / .29, 0, 1) ** 1.6
    w = .158 * (1 - v) ** .78 + .003 - .046 * root
    x = u * w + .091 * v - .020 * v**2 - .060 * root
    y = .336 * v - .019 - .044 * u * (1 - v)
    bowl = .088 * (1 - u**2) * (1 - v) ** .65
    thickness = (.032 + .014 * u**2) * (1 - v**5) ** .6 + .002
    z = .065 - .058 * v - .32 * x - bowl + face * thickness
    ear = skin("CatEar", "CatEar", np.stack([x, y, z], axis=-1), np.stack([u, v], axis=-1))
    # Put the seam on the lip, keeping the two paint regions separate on every triangle.
    uv = ear.uv_layers.active.data
    for poly in ear.polygons:
        if np.mean(face.flat[list(poly.vertices)]) > .001:
            for i in poly.loop_indices:
                uv[i].uv.x += 10
    return ear


def dog_ear():
    """The leather lifts away from the temple, falls in a fold and curls forward at the tip."""
    v, a = np.meshgrid(np.linspace(0, 1, 33), TAU * np.arange(30) / 30, indexing="ij")
    u, face = np.cos(a), np.sin(a)
    width = .137 * (1 - v**5) ** .48 * (.58 + .45 * np.sin(v * math.pi * .84)) + .005
    thickness = (.041 + .023 * np.exp(-((v - .25) / .24) ** 2)) * (1 - v**6) ** .5 + .005
    side = .144 * np.sin(v * 2.18) + .028 * np.sin(v * math.pi * 2)
    fold = .032 * np.cos(3.9 * u + .6) * np.sin(v * math.pi)
    x = side + face * thickness * np.sin(v * 2.11) + fold - (.23 + .30 * v) * width * u
    y = .062 * np.sin(v * 4.4) - .351 * v**1.42 + face * thickness * np.cos(v * 2.11)
    z = width * u + .113 * v**2 - .04 * np.sin(math.pi * v)
    return skin("DogEar", "DogEar", np.stack([x, y, z], axis=-1), np.stack([u, v], axis=-1))


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    head("CatHead", kitten)
    head("DogHead", puppy)
    for part in (cat_ear(), dog_ear(), nose(True), nose(False), whiskers()):
        node(part.name, (0, 0, 0), mesh=part)
    bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_yup=True, export_cameras=False,
                              export_lights=False, export_animations=False)
