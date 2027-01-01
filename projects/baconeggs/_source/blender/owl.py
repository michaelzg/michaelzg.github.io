"""Pepper in A Little Shelter. Run Blender -b --factory-startup --python _source/blender/owl.py.

+Y is up and +Z points to his beak. Rust moves the head and beak together,
mirrors the foot and wing, and opens the near wing about its shoulder.
"""
import os
import sys

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
from campfire import TAU, node  # noqa: E402
from raccoon import ball, blend, both, cast, clumps, normals, skin  # noqa: E402

OUT = os.path.normpath(os.path.join(HERE, "..", "models", "owl.glb"))


def part(name, pieces):
    """Join the separate feathers etc. into one draw per moving part."""
    main = None
    for p, uv in pieces:
        obj = node(name, (0, 0, 0), mesh=skin(name, name, p, uv))
        obj.select_set(True)
        if main is None:
            main = obj
    if len(bpy.context.selected_objects) > 1:
        bpy.context.view_layer.objects.active = main
        bpy.ops.object.join()
    main.select_set(False)


def surface(rows, seg):
    t, a = np.meshgrid(np.linspace(0, 1, rows), TAU * np.arange(seg) / seg, indexing="ij")
    return t, np.cos(a), np.sin(a)


def skull(p):
    return blend(
        ball(p, (0, .025, -.026), (.594, .477, .481)),
        ball(both(p), (.249, -.039, .216), (.317, .339, .282)),  # facial discs
        ball(both(p), (.265, -.139, .023), (.331, .257, .338)),  # cheek ruff
        k=.074,
    )


def plumage(head):
    # Overlapping rows of down everywhere but the face. The bulges of
    # the two facial discs carry his eyes round into a three-quarter view.
    t, c, s = surface(48 if head else 37, 80 if head else 64)
    angle = np.pi * (.002 + .996 * t)
    rays = np.stack([c * np.sin(angle), np.cos(angle), s * np.sin(angle)], axis=-1)
    form = skull if head else lambda p: ball(p, (0, 0, 0), (.56, .58, .48))
    p = cast(form, np.zeros(3), rays)
    tufts = clumps(t, np.arctan2(s, c) / TAU, 9, 16, 6.)
    amount = np.clip(4 * np.sin(angle) - .2, 0, 1)
    if head:
        amount *= np.clip((.28 - p[..., 2]) / .18, 0, 1)
        # Three distinct scallops sweep back from each cheek.
        for i in range(3):
            wave = np.clip(1 - abs(p[..., 1] - .045 + .116 * i) * 15, 0, 1)
            push = wave * np.exp(-((p[..., 2] - .04) / .226) ** 2)
            p[..., 0] *= 1 + push * (.084 + .015 * i)
            p[..., 1] -= .048 * push
    else:
        p[..., 0] *= 1 - .1 * p[..., 1]
    p += (normals(form, p) * .022 - [0, .029, 0]) * (amount * tufts)[..., None]
    yield p, np.stack([t, np.zeros_like(t)], axis=-1)

    # Paired little horns with a shorter blade behind each. A short fan
    # of barred tail feathers peeks out behind the perch.
    t, u, v = surface(15, 16)
    if head:
        for side in (-1, 1):
            for i in range(2):
                x = .32 + .153 * t + .068 * t**2 + .048 * i - .036 * t * i
                w = .17 * (1 - t)**.77 * (.9 + .7 * t) + .002
                y = .286 + (.322 - .092 * i) * t - .42 * u * w
                z = .058 + .057 * t - .123 * t**2 - .104 * i + .59 * v * w
                yield np.stack([side * (x + u*w), y, z], axis=-1), np.stack([u + 4, t], axis=-1)
    else:
        for i in range(-2, 3):
            w = .114 * np.sin(np.pi * t)**.48 + .003
            x = i * (.056 + .056 * t) + w * u
            y = -.06 - .283 * t - .012 * abs(i) + .43 * w * v
            z = -.23 - (.546 - .034 * abs(i)) * t
            yield np.stack([x, y, z], axis=-1), np.stack([u + 4, t], axis=-1)


def beak():
    t, u, v = surface(20, 24)
    w = .109 * np.sin(np.pi * t)**.57 * (1.26 - .78 * t) + .001
    x = u * w
    y = -.042 - .181 * t + .036 * v * (1 - t)
    z = .424 + .202 * np.sin(1.78 * t) + .106 * v * (1 - t)**.7
    yield np.stack([x, y, z], axis=-1), np.stack([u, t], axis=-1)


def foot():
    t, u, v = surface(14, 14)
    # A short shank ending in three plump toes with curled tips.
    w = .075 * np.sin(np.pi*t)**.5 + .002
    p = np.stack([w * u, .018 + .276 * t, w * v - .049 * t], axis=-1)
    yield p, np.stack([u, t * .4], axis=-1)
    for toe in (-1, 0, 1):
        w = .061 * np.sin(np.pi*t)**.45 + .001
        x = toe * (.015 + .109 * t) + w * u
        y = .056 + w * v * .9 - .048 * t**8
        z = -.053 + (.302 - .043 * abs(toe)) * t
        yield np.stack([x, y, z], axis=-1), np.stack([u, t], axis=-1)


def wing():
    # Shoulder, then primaries, then smaller overlapping coverts. All
    # share a camber so the extended wing makes a shallow umbrella.
    def arch(x, z):
        return .16 * np.sin(2.35 * x) - .25 * z**2 - .044 * x

    t, u, v = surface(26, 32)
    r = np.sin(np.pi * t)**.54 + .003
    x, z = .996 * t - .117, .363 * r * u
    y = arch(x, z) + .141 * r * v
    yield np.stack([x, y, z], axis=-1), np.stack([u, t], axis=-1)
    t, u, v = surface(16, 12)
    for row, count in enumerate((8, 7)):
        for i in range(count):
            # Fan toward the tips. +Z is the leading edge.
            h = i / (count - 1)
            end = 1.44 - .451 * (1 - h)**2 - .19 * h**8 - .382 * row
            x = .21 + (end - .21) * t
            w = (.108 + .013 * row) * np.sin(np.pi * t)**.44 + .002
            z = -.206 + .414 * h + t * (-.301 + .437 * h) + w * u
            y = arch(x, z) + .009 * i + .075 * row - .054 + w * (.36 * v + .118 * u)
            yield np.stack([x, y, z], axis=-1), np.stack([u + 4 * (1 + row), t], axis=-1)


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    part("OwlHead", plumage(True))
    part("OwlBeak", beak())
    part("OwlBody", plumage(False))
    part("OwlFoot", foot())
    part("OwlWing", wing())
    bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_yup=True,
                              export_cameras=False, export_lights=False, export_animations=False)
