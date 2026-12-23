"""Embed the original Snowpost glyphs in card.css with fontTools and Brotli."""
from base64 import b64encode
from io import BytesIO
import re
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

# Original bitmaps, one row per word. The last row sits on the baseline
# except for the explicitly listed descenders.
LETTERS = r"""
A .###. #...# #...# ##### #...# #...# #...#
B ####. #...# #...# ####. #...# #...# ####.
C .#### #.... #.... #.... #.... #.... .####
D ####. #...# #...# #...# #...# #...# ####.
E #### #... #... ###. #... #... ####
F #### #... #... ###. #... #... #...
G .#### #.... #.... #.### #...# #...# .###.
H #...# #...# #...# ##### #...# #...# #...#
I ### .#. .#. .#. .#. .#. ###
J ..### ...#. ...#. ...#. ...#. #..#. .##..
K #...# #..#. #.#.. ##... #.#.. #..#. #...#
L #... #... #... #... #... #... ####
M #...# ##.## #.#.# #.#.# #...# #...# #...#
N #...# ##..# ##..# #.#.# #..## #..## #...#
O .###. #...# #...# #...# #...# #...# .###.
P ####. #...# #...# ####. #.... #.... #....
Q .###. #...# #...# #...# #.#.# #..#. .##.#
R ####. #...# #...# ####. #.#.. #..#. #...#
S .#### #.... #.... .###. ....# ....# ####.
T ##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
U #...# #...# #...# #...# #...# #...# .###.
V #...# #...# #...# #...# .#.#. .#.#. ..#..
W #...# #...# #...# #.#.# #.#.# #.#.# .#.#.
X #...# #...# .#.#. ..#.. .#.#. #...# #...#
Y #...# #...# .#.#. ..#.. ..#.. ..#.. ..#..
Z ##### ....# ...#. ..#.. .#... #.... #####
a .##. ...# .### #..# .###
b #... #... ###. #..# #..# #..# ###.
c .### #... #... #... .###
d ...# ...# .### #..# #..# #..# .###
e .##. #..# #### #... .###
f .## .#. ### .#. .#. .#. .#.
g .### #..# #..# #..# .### ...# ###.
h #... #... ###. #..# #..# #..# #..#
i # . # # # # #
j ..# ... ..# ..# ..# ..# ..# ..# ##.
k #... #... #..# #.#. ##.. #.#. #..#
l #. #. #. #. #. #. ##
m ####. #.#.# #.#.# #.#.# #.#.#
n ###. #..# #..# #..# #..#
o .##. #..# #..# #..# .##.
p ###. #..# #..# #..# ###. #... #...
q .### #..# #..# #..# .### ...# ...#
r #.## ##.. #... #... #...
s .### #... .##. ...# ###.
t .#. ### .#. .#. .#. .##
u #..# #..# #..# #..# .###
v #...# #...# #...# .#.#. ..#..
w #...# #...# #.#.# #.#.# .#.#.
x #...# .#.#. ..#.. .#.#. #...#
y #..# #..# #..# #..# .### ...# ###.
z #### ...# .##. #... ####
0 .###. #...# #..## #.#.# ##..# #...# .###.
1 .#. ##. .#. .#. .#. .#. ###
2 .###. #...# ....# ...#. ..#.. .#... #####
3 ####. ....# ....# .###. ....# ....# ####.
4 ...#. ..##. .#.#. #..#. ##### ...#. ...#.
5 ##### #.... #.... ####. ....# ....# ####.
6 .###. #.... #.... ####. #...# #...# .###.
7 ##### ....# ...#. ..#.. ..#.. .#... .#...
8 .###. #...# #...# .###. #...# #...# .###.
9 .###. #...# #...# .#### ....# ....# .###.
! # # # # # . #
" #.# #.# #.# ... ... ... ...
# .#.#. .#.#. ##### .#.#. ##### .#.#. .#.#.
$ ..#.. .#### #.#.. .###. ..#.# ####. ..#..
% ##..# ##..# ...#. ..#.. .#... #..## #..##
& .##.. #..#. #.#.. .#... #.#.# #..#. .##.#
' # # # . . . .
( ..# .#. #.. #.. #.. .#. ..#
) #.. .#. ..# ..# ..# .#. #..
* ..#.. #.#.# .###. .#.#. ..... .....
+ ..#.. ..#.. ##### ..#.. ..#.. .....
, .# #.
- #### .... .... ....
. #
/ ....# ....# ...#. ..#.. .#... #.... #....
: # . . #
; .# .. .. .# #.
< ..# .#. #.. .#. ..# ...
= #### .... #### ....
> #.. .#. ..# .#. #.. ...
? .###. #...# ....# ...#. ..#.. ..... ..#..
@ .###. #...# #.### #.#.# #.### #.... .####
[ ### #.. #.. #.. #.. #.. ###
\ #.... #.... .#... ..#.. ...#. ....# ....#
] ### ..# ..# ..# ..# ..# ###
^ ..#.. .#.#. #...# ..... ..... ..... .....
_ #####
` #. .# .. .. .. .. ..
{ .## .#. .#. #.. .#. .#. .##
| # # # # # # #
} ##. .#. .#. ..# .#. .#. ##.
~ .#..# #.##. ..... ..... .....
… #.#.#
· # . .
– ###### ...... ...... ......
— ######## ........ ........ ........
’ .# .# #. .. .. .. ..
"""
UNIT = 128  # Eight pixels per em.


def outline(rows, descent):
    """Cancel shared edges and follow the remaining clockwise pixel outlines."""
    edges = set()
    for i, row in enumerate(rows):
        assert len(row) == len(rows[0])
        for x, bit in enumerate(row):
            if bit == '.':
                continue
            y = len(rows) - i - 1 - descent
            square = [(x, y), (x, y+1), (x+1, y+1), (x+1, y), (x, y)]
            for a, b in zip(square, square[1:]):
                if (b, a) in edges:
                    edges.remove((b, a))
                else:
                    edges.add((a, b))
    pen = TTGlyphPen(None)
    while edges:
        start, end = min(edges)
        points = [start]
        edges.remove((start, end))
        while end != start:
            x, y = end
            dx, dy = x - points[-1][0], y - points[-1][1]
            points.append(end)
            # At diagonal joins, keep touching corners on separate contours.
            for step in [(dy, -dx), (dx, dy), (-dy, dx)]:
                next_point = x + step[0], y + step[1]
                if (end, next_point) in edges:
                    edges.remove((end, next_point))
                    end = next_point
                    break
        for i, (x, y) in enumerate(points):
            a, b = points[i-1], points[(i+1) % len(points)]
            if a[0] != b[0] and a[1] != b[1]:
                (pen.lineTo if i else pen.moveTo)((x*UNIT, y*UNIT))
        pen.closePath()
    return pen.glyph()


def build():
    glyphs = {'.notdef': outline('#### #..# #..# #..# #..# #..# ####'.split(), 0),
              'space': outline([], 0)}
    metrics = {'.notdef': (5*UNIT, 0), 'space': (3*UNIT, 0)}
    cmap = {32: 'space', 160: 'space'}
    for line in LETTERS.strip().splitlines():
        char, *rows = line.split()
        name = f'uni{ord(char):04X}'
        cmap[ord(char)] = name
        descent = 2 if char in 'gjpqy' else int(char in ',;_')
        glyphs[name] = outline(rows, descent)
        metrics[name] = ((len(rows[0])+1)*UNIT, 0)
    assert all(n in cmap for n in range(32, 127))
    font = FontBuilder(8*UNIT, isTTF=True)
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap(cmap)
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(metrics)
    font.setupHorizontalHeader(ascent=7*UNIT, descent=-2*UNIT)
    font.setupNameTable(dict(familyName='Snowpost', styleName='Regular',
                             fullName='Snowpost Regular', psName='Snowpost-Regular',
                             version='Version 1.0', uniqueFontIdentifier='Snowpost 1.0'))
    font.setupOS2(sTypoAscender=7*UNIT, sTypoDescender=-2*UNIT, sTypoLineGap=0,
                  usWinAscent=7*UNIT, usWinDescent=2*UNIT, sxHeight=5*UNIT,
                  sCapHeight=7*UNIT, fsType=0)
    font.setupPost()
    font.setupMaxp()
    font.font['head'].created = font.font['head'].modified = 3859833600
    font.font.recalcTimestamp = False
    font.font.flavor = 'woff2'
    output = BytesIO()
    font.save(output)
    css = Path(__file__).resolve().parent.parent / 'card.css'
    src = 'data:font/woff2;base64,' + b64encode(output.getvalue()).decode('ascii')
    updated, count = re.subn(r'data:font/woff2;base64,[a-zA-Z0-9+=/]+', src, css.read_text())
    if count != 1:
        raise ValueError("Expected a single embedded Snowpost font in card.css")
    css.write_text(updated)


if __name__ == '__main__':
    build()
