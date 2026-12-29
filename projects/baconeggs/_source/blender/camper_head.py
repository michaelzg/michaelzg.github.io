"""Camper portrait. -X faces forward, +Y is up. The hinge sits between the ears.

camper_face.json is the cropped, open half-head from GEO-body_female_stylized,
Blender Studio Human Base Meshes 1.4.1 (CC0). The outer loops are retained so
the skin, wet line, and lashes can all use exactly the same edge while blinking.
"""
import json
from math import atan2, cos, exp, pi, sin, sqrt
from pathlib import Path

from mathutils import Vector
from mathutils.geometry import barycentric_transform
from mathutils.bvhtree import BVHTree

from campfire import TAU, grid_faces, mesh, node, smooth, to_blender


def rgb(color):
    return Vector(((color >> shift & 255) / 255) ** 2.2 for shift in (16, 8, 0))


def build(name, points, faces, uv, colors=None, closed=False, **poses):
    data = mesh(name, "M_" + name, points, faces, uv, closed=closed)
    if colors:
        tint = data.color_attributes.new(name="Tint", type="FLOAT_COLOR", domain="POINT")
        for v, c in zip(tint.data, colors, strict=True):
            v.color = (*c, 1.)
    ob = node(name, (0, 0, 0), mesh=data)
    if poses:
        ob.shape_key_add(name="Rest")
        for label, target in poses.items():
            key = ob.shape_key_add(name=label)
            for v, p in zip(key.data, target, strict=True):
                v.co = to_blender(p)
    return ob


def tube(batch, rings, sides=10):
    """An elliptical sweep. Rings include centre point and two signed radii."""
    pts, faces, uv = batch
    start = len(pts)
    for j, (p, w, r) in enumerate(rings):
        for i in range(sides):
            t = i * TAU / sides
            pts.append(p + w*cos(t) + r*sin(t))
            uv.append((i / sides, j / (len(rings)-1)))
    faces.extend(tuple(start + i for i in f) for f in grid_faces(len(rings), sides))
    faces.append(tuple(range(start, start+sides)))
    faces.append(tuple(range(len(pts)-sides, len(pts))))


def sculpt(u, d, h):
    """Sculpt in the source cage's millimetres before converting to stage units."""
    front = smooth(-55, -108, d)
    mouth = exp(-((h+20)/33)**2) * front
    nose = exp(-((h-17)/21)**2 - (u/25)**2) * front
    # Reduce the exaggeration around the muzzle, round the jaw and chin.
    lips = exp(-((h+22)/23)**2 - (u/41)**2)*front
    bridge = exp(-((h-42)/26)**2 - (u/22)**2)*front
    d += 5*mouth + 5*nose + 6*bridge
    d += (-129+.007*u*u-d)*.67*lips
    h += 4*mouth + 6*nose
    u *= 1 - .49*nose + .018*mouth
    ear = smooth(88, 111, u)*smooth(-65, -31, d)
    h += (35-h)*.28*ear
    u -= 18*ear
    # Round the chin and carry the volume of the cheeks around to the temples.
    u *= 1 + .096*exp(-((h+56)/23)**2) - .028*exp(-((h+18)/26)**2)
    h += 4.5*exp(-((h+66)/21)**2 - (u/25)**2)*front
    d -= 3*exp(-((h+50)/22)**2)*front
    d -= 7*exp(-((h-26)/27)**2 - ((u-58)/32)**2)*front
    return Vector(((d+25)*.00542, (h-71)*.00502, u*.00558))


def portrait(hair_surface):
    cage = json.loads(Path(__file__).with_name("camper_face.json").read_text())
    pts, faces, uv, colors, smile, blink = [], [], [], [], [], []
    rest = [sculpt(*v) for v in cage["vertices"]]
    # Relax the dense nose, lips and ear loops. Preserve the midline and
    # the open eyelid edges so the two sides join without a step.
    neighbors = [set() for p in rest]
    for face in cage["faces"]:
        for a, b in zip(face, face[1:]+face[:1]):
            neighbors[a].add(b)
            neighbors[b].add(a)
    for _ in range(5):
        result = []
        for i, p in enumerate(rest):
            x, y, z = p
            weight = .68*smooth(.24,.13,z)*smooth(-.06,-.22,y)*smooth(-.55,-.30,y)*smooth(-.41,-.50,x)
            weight += .24*smooth(-.24,-.45,y)*smooth(-.38,-.50,x)
            q = sum((rest[j] for j in neighbors[i]), Vector())/len(neighbors[i])
            if z == 0:
                q.z = 0.
            result.append(p.lerp(q, weight))
        rest = result
    # Keep the lip seam closed and preserve the bow and rolled lower lip.
    for k, row in enumerate(cage["lips"][:3]):
        for j, i in enumerate(row):
            p = rest[i]
            w = max(0., 1.-(p.z/.175)**2)
            bow = .010*exp(-((p.z-.045)/.034)**2)
            dy = (.002, .022+bow, .040+bow) if j <= 7 else (-.002,-.030,-.051)
            p.y = -.429 + w*(dy[k]-.008+.004*exp(-(p.z/.047)**2))
            p.x -= (.008,.022,.011)[k]*w
    shut = [p.copy() for p in rest]
    lids = cage["lids"]
    # Round the opening over the pupil. Slide the upper lid farther
    # than the lower. The next loops follow, taking up the extra skin.
    for j, i in enumerate(lids[0]):
        a = pi*j/18
        t = .5 - .5*cos(a)
        arc = abs(sin(a))
        x = .102+.309*t
        y = -.077+.012*t
        z = -.554+.101*t-.060*arc
        dome = (.092 if j < 18 else -.067) * arc**1.1 * (1.12-.24*t)
        opened = Vector((z, y+dome, x))
        closed = Vector((z-.004*arc, y-.012*arc, x))
        shift = opened-rest[i]
        for ring, strength, slide in zip(lids, (1., .95, .84, .62, .36), (1., .94, .72, .41, .16)):
            k = ring[j]
            rest[k] += strength*shift
            shut[k] = rest[k] + slide*(closed-opened)
    # Tint the actual lip loops, including the recessed line between them.
    lip = {}
    for ring, weight in zip(cage["lips"], (1.8, 1., .05, .00)):
        for j, i in enumerate(ring):
            lip[i] = weight * (1. if j <= 7 or weight > 1 else .76)
    # Join the lip margins across the mouth cavity.
    mouth = cage["lips"][0]
    half = cage["faces"] + [[mouth[i], mouth[i+1], mouth[-2-i], mouth[-1-i]] for i in range(6)]
    half.append([mouth[6], mouth[7], mouth[8]])
    center = {}
    for s in (1, -1):
        index = []
        for i, p in enumerate(rest):
            x, y, z = p
            if z == 0 and i in center:
                index.append(center[i])
                continue
            if z == 0:
                center[i] = len(pts)
            index.append(len(pts))
            # A rounded smile lifts the outer thirds of the lip and cheek.
            # Keep both the height and slope continuous across the midline.
            corner = smooth(.032,.182,z)*exp(-((y+.435)/.122)**2)*smooth(-.37,-.53,x)
            cheek = exp(-((y+.236)/.143)**2-((z-.326)/.17)**2)*smooth(-.30, -.44, x)
            tip = exp(-((y+.25)/.066)**2-(z/.074)**2)*smooth(-.61, -.69, x)
            shadow = exp(-((y-.012)/.082)**2-((z-.30)/.18)**2)*smooth(-.36, -.48, x)
            flush = min(1., .50*cheek + .39*tip + .7*smooth(.48, .64, z) + .32*shadow)
            paint = lip.get(i, 0)
            col = rgb(0xffc69f).lerp(rgb(0xee6c66), flush)
            col = col.lerp(rgb(0xd24652), min(1., paint))
            col = col.lerp(rgb(0x8c263e), smooth(1., 1.8, paint))
            if paint == .76:
                col = col.lerp(rgb(0xffbca4), .51*exp(-(z/.061)**2))
            uv.append((0,flush))
            colors.append(col)
            pts.append((x,y+.009*corner,s*z))
            lift = cheek*smooth(-.15,-.265,y)
            smile.append((x+.012*corner-.020*lift, y+(.059+s*.006)*corner+.030*lift, s*(z+.027*corner)))
            dx, dy, dz = shut[i]-p
            blink.append((x+dx,y+dy+.009*corner,s*(z+dz)))
        faces.extend(tuple(index[i] for i in (f if s > 0 else reversed(f))) for f in half)
    # A dusting of freckles sits on the same triangles in every expression.
    surface = BVHTree.FromPolygons(pts, faces)
    for side in (-1,1):
        for j, (a, b, r) in enumerate([(.119,-.236,.004),(.157,-.222,.007),(.196,-.249,.005),
                (.239,-.224,.008),(.285,-.208,.005),(.308,-.253,.005),(.353,-.221,.007),(.378,-.197,.005)]):
            start = len(pts)
            for k in range(8):
                y = b+r*sin(k*TAU/8)+side*.011*cos(j*2)
                z = side*(a+r*cos(k*TAU/8))
                point, _, face, _ = surface.ray_cast(Vector((-1,y,z)), Vector((1,0,0)))
                tri = faces[face][:3]
                for target in (smile, blink):
                    q = barycentric_transform(point, *(pts[v] for v in tri), *(target[v] for v in tri))
                    target.append(q-Vector((.002,0,0)))
                pts.append(point-Vector((.002,0,0)))
                uv.append((0,0))
                colors.append(rgb(0xde8c62))
            loop = tuple(range(start,start+8))
            faces.append(loop if side == 1 else loop[::-1])
    # Bake a soft shadow from the fringe in the face's spare UV channel.
    sky = [Vector((-.66 + .47*cos(i*2.4), 1.+.3*sin(i), .70*sin(i*2.4))).normalized()
           for i in range(32)]
    for i, p in enumerate(pts):
        if p[1] < -.19:
            continue
        mask = 0
        for ray in sky:
            distance = hair_surface.ray_cast(p, ray, .68)[3]
            if distance is not None:
                mask += 1.-smooth(.15,.68,distance)
        uv[i] = (mask/len(sky)*smooth(-.19,.10,p[1]), uv[i][1])
    build("Face", pts, faces, uv, colors, Smile=smile, Blink=blink)
    brows = [], [], []
    for s in (1, -1):
        rings = []
        for i in range(24):
            t = i / 23
            y = .124 + .043*sin(pi*t**1.3) - .058*t + s*.010
            z = s*(.105 + .329*t)
            point = surface.ray_cast(Vector((-1,y,z)), Vector((1,0,0)))[0]
            r = (.002 + .017*sin(pi*t)**.49)*(1.54-1.38*t)
            rings.append((point+Vector((-.004,0,0)),Vector((0,r,0)),Vector((.008,0,0))))
        tube(brows, rings, 8)
    build("Brow", *brows, closed=True)
    return [rest[i] for i in lids[0]], [shut[i] for i in lids[0]]


def iris(u, h):
    r = sqrt(u*u+h*h)
    # A dark limbal ring, flecks in the stroma, and two reflected lights.
    angle = atan2(h,u)
    light = smooth(.44,-.83,h) + .055*sin(24*angle + 4*r) + .035*sin(39*angle-5*r)
    ring = rgb(0x103d53).lerp(rgb(0x3bccc4), max(0.,min(1.,light)))
    ring = ring.lerp(rgb(0x94e6cd), .48*smooth(.56,.81,r)*smooth(.08,-.47,h))
    col = ring.lerp(rgb(0x19253b), smooth(.82,.957,r))
    col = col.lerp(rgb(0x100f23), 1-smooth(.528,.58,r))
    col = col.lerp(rgb(0xfff6ef), smooth(.987,1.036,r))
    col *= 1-.34*smooth(.19,.90,h)
    col = col.lerp(rgb(0xffffff), 1-smooth(.129,.173,((u+.30)**2+(h-.36)**2)**.5))
    return col.lerp(rgb(0xffedbb), 1-smooth(.064,.104,((u-.42)**2+(h+.39)**2)**.5))


def eyes(opened, shut):
    pts, faces, uv, tint, blink = [], [], [], [], []
    lashes = [], [], []
    shut_lashes = [], [], []
    # Bridge the exact lid contours, sharing their blink. The iris is curved
    # and has a consistent sightline across both eyes in the head's frame.
    cols, rows = 73, 37
    for s in (1, -1):
        start = len(pts)
        for row in range(rows):
            y = row/(rows-1)
            for col in range(cols):
                a, b = divmod(col, 4)
                def globe(rim):
                    top = rim[a].lerp(rim[a+1], b/4)
                    low = rim[-a].lerp(rim[-a-1], b/4)
                    p = low.lerp(top, y)
                    p.x -= .0008 + .036*y*(1-y)*(top.y-low.y)/.116
                    p.z *= s
                    return p
                p = globe(opened)
                # Small convergence and a downcast gaze towards the spirit.
                u = (p.z-.248*s+.015)/.101
                v = (p.y+.073)/.102
                tint.append(iris(u,v)*(1-.24*smooth(.73,1.,y)))
                pts.append(p)
                blink.append(globe(shut))
                uv.append((u,v))
        for f in grid_faces(rows, cols, wrap_cols=False):
            faces.append(tuple(start+i for i in (f if s > 0 else reversed(f))))
        for rim, batch in ((opened,lashes), (shut,shut_lashes)):
            for upper in (True,False):
                rings = []
                for j in range(22 if upper else 19):
                    t = j/18
                    p = rim[min(18,j) if upper else -j].copy()
                    p.z *= s
                    p.x -= .009
                    if j > 18:
                        p += Vector((.009,.009,.009*s))*(j-18)
                    r = .002+.013*sin(pi*min(1.,t))+.006*t
                    if j > 18:
                        r = .010*(21.1-j)/3
                    if not upper:
                        r = .0009 + .0023*t
                    p.y += r*.55
                    rings.append((p, Vector((0,r,0)), Vector((r*1.32,0,-s*r*.36))))
                tube(batch,rings,8)
            # Taper the outer lashes into the lid, even as it closes.
            for j, reach in ((13,.032), (15,.041), (17,.038)):
                root = rim[j].copy()
                root.z *= s
                rings = []
                for k in range(5):
                    t = k/4
                    center = root + Vector((-.014-.028*t, .005+reach*t*t, s*reach*t))
                    r = .010*(1.04-t)
                    rings.append((center, Vector((0,r,0)), Vector((r,0,s*r))))
                tube(batch,rings,6)
    build("Eye", pts, faces, uv, tint, Blink=blink)
    build("Ink", *lashes, closed=True, Blink=shut_lashes[0])


def hair():
    locks = [], [], []
    # Hairline under the swept part. Cut away above the ears and fill the nape.
    cap = []
    for j in range(17):
        for i in range(64):
            a = TAU*i/64-pi
            edge = .46 - .66*smooth(.36,1.41,abs(a)) - .97*smooth(1.51,2.42,abs(a))
            lat = edge + (1.56-edge)*(j/16)
            r = (.702+.009*cos(14*a+lat))*cos(lat)*(.966+.034*smooth(0,3,j))
            cap.append((.02-r*cos(a), .01+.764*sin(lat), .91*r*sin(a)))
    locks[0].extend(cap)
    locks[1].extend(grid_faces(17,64))
    locks[1].extend([tuple(range(64)), tuple(range(16*64,17*64))])
    locks[2].extend((i/64,j/16) for j in range(17) for i in range(64))

    def curl(path, normal, depth=.52, sides=12):
        # The radius is another spline channel. Rotate the flattened sections
        # gradually along each wave to avoid a hard turn at a tangent.
        path = [Vector(row) for row in path]
        steps = 7
        points = []
        for i in range(len(path)-1):
            a, b, c, d = path[max(i-1,0)], path[i], path[i+1], path[min(i+2,len(path)-1)]
            for j in range(steps):
                t = j/steps
                points.append(b+.5*t*((c-a)+t*((2*a-5*b+4*c-d)+t*(3*(b-c)+d-a))))
        points.append(path[-1])
        rings = []
        out = Vector(normal).normalized()
        for i, p in enumerate(points):
            axis = (points[min(len(points)-1,i+1)]-points[max(0,i-1)]).xyz.normalized()
            width = out.cross(axis).normalized()
            out = axis.cross(width)
            r = max(.003,p.w)
            rings.append((p.xyz, width*r, out*r*depth))
        tube(locks,rings,sides)

    # Off-centre part. One side sweeps across the forehead in a loose S,
    # the other rolls back behind the ear. Finer strands break the silhouette.
    front = (-1,.26,0)
    curl([(-.22,.586,.19,.070),(-.487,.579,-.037,.133),(-.597,.406,-.288,.153),
          (-.543,.185,-.465,.122),(-.411,-.152,-.567,.082),(-.502,-.435,-.591,.056),
          (-.557,-.678,-.459,.003)],front,.62)
    curl([(-.286,.574,.16,.061),(-.617,.457,.031,.095),(-.696,.30,-.182,.095),
          (-.599,.157,-.368,.053),(-.472,-.072,-.556,.004)],front)
    curl([(-.49,.41,.142,.025),(-.712,.311,-.001,.020),(-.735,.213,-.201,.014),
          (-.629,.079,-.363,.002)],front,.75,8)
    curl([(-.141,.525,.172,.127),(-.44,.548,.337,.185),(-.498,.41,.504,.156),
          (-.362,.263,.603,.140),(-.144,.208,.663,.125),(.116,.198,.645,.089),
          (.28,.119,.608,.003)],(-.61,.71,.42),.62)
    curl([(-.262,.555,.078,.059),(-.609,.477,.224,.086),(-.582,.305,.429,.087),
          (-.417,.211,.561,.058),(-.228,.168,.648,.003)],(-1,.28,.43),.68)
    curl([(-.423,.525,.107,.017),(-.669,.357,.273,.024),(-.614,.211,.446,.016),
          (-.489,.063,.531,.002)],(-1,0,.51),.68,8)
    curl([(-.391,.38,-.205,.099),(-.463,.353,-.438,.139),
          (-.304,.166,-.596,.155),(-.153,-.039,-.588,.096),(.05,-.04,-.602,.003)],(-.6,.1,-1))
    curl([(-.484,.362,-.167,.037),(-.693,.22,-.228,.039),(-.611,.099,-.398,.025),
          (-.597,-.053,-.484,.003)],front,.66,8)
    curl([(-.426,.565,.065,.010),(-.673,.384,.11,.016),(-.667,.21,.297,.014),
          (-.535,.096,.473,.002)],front,.68,8)
    for s in [-1, 1]:
        curl([(-.198,.475,.417*s,.127),(-.333,.22,.563*s,.123),(-.291,-.094,.592*s,.102),
              (-.376,-.366,.63*s,.070),(-.555,-.556,.621*s,.039),
              (-.552,-.678,.568*s,.003)],(-.65,0,s),.73)
        curl([(-.379,.25,.454*s,.028),(-.463,.066,.514*s,.040),(-.392,-.196,.56*s,.033),
              (-.432,-.418,.53*s,.024),(-.593,-.557,.515*s,.002)],(-.74,0,s),.69,8)
        curl([(-.27,.424,.388*s,.092),(-.267,.255,.596*s,.117),(-.119,.061,.632*s,.104),
              (.09,.018,.594*s,.084),(.251,-.093,.58*s,.004)],(-.68,.33,s))
    for s in (-1,1):
        # Crown and cascading outer layers. Lift clear of the scarf and let
        # the loose ends settle down the back, out of phase with each other.
        for j in range(7):
            a = 1.52+j*.255
            x, z = -cos(a), s*sin(a)
            tip = a+.10*sin(3*j+s)
            wave = .136*cos(3*j+.6*s)
            h = 1.86 + .080*j + .214*sin(4*j+s)
            curl([(-.24,.53,.16,.095),(-.091+.31*x,.665,.31*z+.07,.182),
                  (.045+.641*x,.421,.593*z,.206),(.249+.624*x,-.012,.667*z,.184),
                  (.391+.62*x,-.56,.827*z+.07,.232),
                  (.424+.733*x,-1.013,.984*z+.196,.198),
                  (.625-.834*cos(tip),-1.36+.55*wave,1.061*s*sin(tip)+.324,.110),
                  (.722-.868*cos(tip),-h,1.082*s*sin(tip)+.311,.003)],
                 (x,.88,z),.64)
        curl([(-.278,.556,.22*s,.144),(-.164,.416,.601*s,.166),(.126,.186,.702*s,.141),
              (.454,.079,.58*s,.152),(.619,-.215,.522*s,.004)],(-.31,.55,s))
        curl([(-.059,.435,.55*s,.045),(.295,.269,.704*s,.063),(.526,-.137,.67*s,.079),
              (.293,-.659,.914*s,.114),(.515,-1.144,1.115*s+.18,.114),
              (.354,-1.614,1.165*s+.31,.079),(.564,-1.955,1.08*s+.37,.004)],(.23,.20,s),.78)
        curl([(.301,.121,.584*s,.023),(.421,-.27,.81*s,.034),(.244,-.749,1.024*s,.049),
              (.524,-1.227,1.222*s+.132,.043),(.423,-1.696,1.185*s+.274,.002)],(0,0,s),.74,8)
    # Nearby waves occlude the sky in the valleys between the locks.
    tree = BVHTree.FromPolygons(locks[0], locks[1])
    sky = [Vector((cos(i*2.4), .24 + (i % 5)*.37, sin(i*2.4))).normalized() for i in range(20)]
    tints = []
    for p in locks[0]:
        nearby = 0
        for ray in sky:
            distance = tree.ray_cast(Vector(p)+ray*.004, ray, .25)[3]
            if distance is not None:
                nearby += 1.-smooth(.008, .25, distance)
        tints.append(Vector((1,1,1)).lerp(Vector((.39,.36,.56)),nearby/len(sky)))
    build("Hair", *locks, colors=tints, closed=True)
    return tree


def jewelry(hair_surface):
    gold = [], [], []
    gem = [], [], []

    def drop(batch, center, w, h):
        rings = []
        for j in range(11):
            t = j*pi/10.001
            r = w*(sin(t)+.011)
            rings.append((Vector(center)+Vector((0,h*cos(t),0)), Vector((r,0,0)),Vector((0,0,r))))
        tube(batch, rings)

    for s in (1,-1):
        drop(gold,(-.012,-.234,.564*s),.037,.037)
        drop(gold,(-.035,-.264,.588*s),.030,.042)
        drop(gold,(-.082,-.292,.643*s),.053,.073)
        drop(gem,(-.094,-.292,.661*s),.044,.061)
    # A brass compass rose and a tiny companion pin echo the jacket patch.
    for x, y, r in [(-.285,.22,.135),(-.113,.242,.064)]:
        p = hair_surface.ray_cast(Vector((x,y,1)),Vector((0,0,-1)))[0]
        p.z += .024
        right = Vector((.94,.05,.34))
        up = Vector((-.08,1.,-.14))
        star, faces, uv = gold
        center = len(star)
        star.extend((p+Vector((0,0,.031)),p-Vector((0,0,.048))))
        uv.extend([(0,0)]*2)
        for i in range(8):
            a = TAU*i/8 + .24
            length = r*(.265 if i%2 else 1.)
            star.append(p+length*(right*cos(a)+up*sin(a)))
            uv.append((0,0))
            a, b = center+2+i, center+2+(i+1)%8
            faces.extend([(center,a,b), (center+1,b,a)])
        if r > .10:
            drop(gem,p+Vector((0,0,.026)),.027,.031)
    build("Gold", *gold, closed=True)
    build("Gem", *gem, closed=True)


def head():
    surface = hair()
    eyes(*portrait(surface))
    jewelry(surface)
