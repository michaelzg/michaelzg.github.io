"""Pack the Blender exports in _source/models/*.glb into the small files the page loads, models/*.bin.

Run it from anywhere after rebuilding a model. It needs only Python 3:

    python3 _source/pack.py

A full-size export spends 32 bits on every number. Here positions sit on a grid of at most 1/16384 and normals
fold onto a 12-bit octahedron. Each number is stored as the step from the one before, low bytes first and then
high bytes, which the web server's gzip squeezes to about a quarter of what it makes of the .glb. Grid steps are
powers of two, so whole numbers, halves and the mirror plane at x = 0 come back exactly.

assets.rs reads the result. A test there compares every packed model with its .glb, so a stale one fails.
"""

import json
import math
import struct
from array import array
from pathlib import Path

HERE = Path(__file__).resolve().parent
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
TYPE = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}
FINEST = 14      # bits after the point, when the numbers are small enough
NORMAL = 2047    # half width of the octahedron
TURN = 12        # bits after the point in a shape key's normals


class Glb:
    def __init__(self, path):
        data = path.read_bytes()
        size = struct.unpack_from("<I", data, 12)[0]
        self.json = json.loads(data[20:20 + size])
        self.blob = data[28 + size:]

    def _view(self, index, offset, code, count):
        view = self.json["bufferViews"][index]
        if "byteStride" in view:
            raise ValueError("interleaved buffers aren't supported")
        out = array(TYPE[code])
        start = view.get("byteOffset", 0) + offset
        out.frombytes(self.blob[start:start + count * out.itemsize])
        return out

    def read(self, index):
        a = self.json["accessors"][index]
        width, code = WIDTH[a["type"]], a["componentType"]
        if "bufferView" in a:
            out = self._view(a["bufferView"], a.get("byteOffset", 0), code, a["count"] * width)
        else:
            out = array(TYPE[code], [0]) * (a["count"] * width)
        if sparse := a.get("sparse"):
            at, new = sparse["indices"], sparse["values"]
            where = self._view(at["bufferView"], at.get("byteOffset", 0), at["componentType"], sparse["count"])
            what = self._view(new["bufferView"], new.get("byteOffset", 0), code, sparse["count"] * width)
            for i, k in enumerate(where):
                out[k * width:(k + 1) * width] = what[i * width:(i + 1) * width]
        return out


def steps(values, width):
    """Differences from the previous vertex, one component after another, low bytes then high bytes."""
    low, high = bytearray(), bytearray()
    for k in range(width):
        last = 0
        for v in values[k::width]:
            d = ((v - last + 0x8000) & 0xFFFF) - 0x8000
            last = v
            z = ((d << 1) ^ (d >> 15)) & 0xFFFF     # small steps either way become small numbers
            low.append(z & 0xFF)
            high.append(z >> 8)
    return bytes(low + high)


def grid(values):
    """The finest power-of-two grid that holds these numbers in 16 bits."""
    most = max(map(abs, values), default=0)
    return FINEST if most == 0 else min(FINEST, math.floor(math.log2(32767 / most)))


def snap(values, bits):
    return [round(v * (1 << bits)) for v in values]


def fold(normals):
    out = []
    for i in range(0, len(normals), 3):
        x, y, z = normals[i:i + 3]
        if abs(x * x + y * y + z * z - 1) > 1e-2:
            raise ValueError("expected unit normals")
        s = abs(x) + abs(y) + abs(z)
        x, y = x / s, y / s
        if z < 0:
            x, y = math.copysign(1 - abs(y), x), math.copysign(1 - abs(x), y)
        out += [round(x * NORMAL), round(y * NORMAL)]
    return out


def text(s):
    raw = s.encode()
    return struct.pack("<B", len(raw)) + raw


def pack(glb):
    j = glb.json
    out = [b"HRT1", struct.pack("<HH", len(j["nodes"]), len(j["meshes"]))]
    parents = {c: i for i, n in enumerate(j["nodes"]) for c in n.get("children", [])}
    for i, n in enumerate(j["nodes"]):
        if "matrix" in n:
            raise ValueError("expected separate translation, rotation and scale")
        out.append(text(n.get("name", "")))
        out.append(struct.pack("<hh10f", parents.get(i, -1), n.get("mesh", -1), *n.get("translation", (0, 0, 0)),
                               *n.get("rotation", (0, 0, 0, 1)), *n.get("scale", (1, 1, 1))))
    for m in j["meshes"]:
        prims = []
        bits = FINEST
        for p in m["primitives"]:
            a = {k: glb.read(i) for k, i in p["attributes"].items()}
            keys = [(glb.read(t["POSITION"]), glb.read(t["NORMAL"])) for t in p.get("targets", [])]
            # Parts of one mesh share a grid, so the seams between them stay shut. One bit to spare leaves room for
            # rounding both ends of a shape key's moves.
            bits = min(bits, grid(a["POSITION"]), *(grid(move) - 1 for move, _ in keys))
            prims.append((p, a, keys))
        out.append(struct.pack("<H", len(prims)))
        for p, a, keys in prims:
            count = len(a["POSITION"]) // 3
            index = glb.read(p["indices"])
            uv, color = a.get("TEXCOORD_0"), a.get("COLOR_0")
            if count > 0xFFFF:
                raise ValueError("too many vertices for 16-bit indices")
            uv_bits = grid(uv) if uv else 0
            out.append(text(j["materials"][p["material"]]["name"]))
            out.append(struct.pack("<IIBBBBB", count, len(index), bits, bool(uv), uv_bits, bool(color), len(keys)))
            here = snap(a["POSITION"], bits)
            out += [steps(here, 3), steps(fold(a["NORMAL"]), 2), steps(index, 1)]
            if uv:
                out.append(steps(snap(uv, uv_bits), 2))
            if color:
                # Blender writes 16-bit RGBA and the alpha is always one.
                out.append(steps([c for i, c in enumerate(color) if i % 4 != 3], 3))
            for move, normal in keys:
                # Rounding where a vertex ends up, not how far it goes, lets shut eyelids meet.
                there = snap([p + d for p, d in zip(a["POSITION"], move)], bits)
                out += [steps([q - p for q, p in zip(there, here)], 3), steps(snap(normal, TURN), 3)]
    return b"".join(out)


if __name__ == "__main__":
    for source in sorted((HERE / "models").glob("*.glb")):
        packed = pack(Glb(source))
        (HERE.parent / "models" / source.with_suffix(".bin").name).write_bytes(packed)
        print(f"{source.stem}: {source.stat().st_size:,} to {len(packed):,} bytes")
