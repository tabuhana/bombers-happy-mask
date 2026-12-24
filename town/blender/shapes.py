# What the models of Home in 3D are made of. Written the way things stand in the town: x to the right, y up, z to the front.

import math
import random
from contextlib import contextmanager

import bpy
from mathutils import Matrix, Vector, noise

WOOD, WOOD_DARK, WOOD_LIGHT = '#a8623a', '#7d4529', '#d9a467'
CREAM, INK, RED, MINT, GOLD, TEAL = '#f7ecd6', '#352b33', '#dc5a42', '#8fd0b4', '#efbd58', '#2f7a80'
PLUM, PLUM_DARK, LEAF, LEAF_DARK, METAL = '#7c5492', '#4f3766', '#6fae68', '#4a8a58', '#cdc2b2'
PAPER, PINK, SKY, STRAW = '#fdf6e6', '#f0a49a', '#9fcfe0', '#d8a75c'

# Blender's z is up and its y goes away from you.
TURN = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
HERE = [Matrix()]
# What lies flat on something: writing, prints, stitches. It darkens nothing under it.
PRINTS = set()
PRINTING = [False]
# Where light comes from once it is dark: where it is, its colour, and how strong.
LIGHTS = []


# Everything made inside stands on this place, turned like it.
@contextmanager
def place(at=(0, 0, 0), turn=None, size=1.0):
    HERE.append(HERE[-1] @ Matrix.Translation(at) @ (turn or Matrix()) @ Matrix.Scale(size, 4))
    try:
        yield
    finally:
        HERE.pop()


@contextmanager
def printed():
    PRINTING[0] = True
    try:
        yield
    finally:
        PRINTING[0] = False


def spin(x=0, y=0, z=0):
    return Matrix.Rotation(y, 4, 'Y') @ Matrix.Rotation(x, 4, 'X') @ Matrix.Rotation(z, 4, 'Z')


# Lying on its back, so that what was its top is its front.
FACING = spin(x=math.pi / 2)


def linear(colour):
    parts = [int(colour[at:at + 2], 16) / 255 for at in (1, 3, 5)]
    return [part / 12.92 if part <= 0.04045 else ((part + 0.055) / 1.055) ** 2.4 for part in parts] + [1]


def mix(one, other, share):
    parts = [round(int(one[at:at + 2], 16) * (1 - share) + int(other[at:at + 2], 16) * share) for at in (1, 3, 5)]
    return '#' + ''.join(f'{part:02x}' for part in parts)


# `lamp` is what glows only once it is dark.
def paint(colour, rough=0.7, glow=0.0, clear=1.0, lamp=False):
    name = f'{"lamp" if lamp else "paint"} {colour} {rough} {glow} {clear}'
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    surface = made.node_tree.nodes['Principled BSDF']
    surface.inputs['Base Color'].default_value = linear(colour)
    surface.inputs['Roughness'].default_value = rough
    if glow:
        surface.inputs['Emission Color'].default_value = linear(colour)
        surface.inputs['Emission Strength'].default_value = glow
    if clear < 1:
        surface.inputs['Alpha'].default_value = clear
        made.surface_render_method = 'BLENDED'
    return made


def light(at, colour, strong=1.0):
    LIGHTS.append((HERE[-1] @ Vector(at), colour, strong))


def stand(made, at=(0, 0, 0), turn=None):
    bpy.context.collection.objects.link(made)
    if PRINTING[0]:
        PRINTS.add(made.name)
    made.matrix_world = TURN @ HERE[-1] @ Matrix.Translation(at) @ (turn or Matrix())
    return made


# `colour` is one colour, or says for each face which it is.
def shape(name, points, faces, colour, at=(0, 0, 0), turn=None, round=0.0, steps=3, rough=0.7, glow=0.0, clear=1.0, lamp=False, angle=40):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([Vector(point) for point in points], [], faces)
    if callable(colour):
        used = {}
        for nth, face in enumerate(mesh.polygons):
            face.material_index = used.setdefault(colour(nth), len(used))
        for one in used:
            mesh.materials.append(paint(one, rough, glow, clear, lamp))
    else:
        mesh.materials.append(paint(colour, rough, glow, clear, lamp))
    mesh.validate()
    made = stand(bpy.data.objects.new(name, mesh), at, turn)
    bpy.context.view_layer.objects.active = made
    if round:
        bevel = made.modifiers.new('round', 'BEVEL')
        bevel.width, bevel.segments, bevel.limit_method, bevel.angle_limit = round, steps if round > 0.02 else min(steps, 2), 'ANGLE', math.radians(50)
    mesh.polygons.foreach_set('use_smooth', [True] * len(mesh.polygons))
    if not round and angle < 180:
        mesh.set_sharp_from_angle(angle=math.radians(angle))
    return made


def box(size, colour, at=(0, 0, 0), round=0.04, turn=None, taper=1.0, **more):
    w, h, d = (part / 2 for part in size)
    points = [(x * (taper if y < 0 else 1), y, z * (taper if y < 0 else 1)) for y in (-h, h) for x, z in ((-w, -d), (w, -d), (w, d), (-w, d))]
    faces = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]
    return shape('box', points, faces, colour, at, turn, min(round, w, h, d) * 0.98, **more)


# A small thing of which there are many: no round corners.
def chip(size, colour, at=(0, 0, 0), turn=None, **more):
    return box(size, colour, at, round=0, turn=turn, **more)


# An outline seen from above, `high` thick, standing on where it is.
def slab(outline, high, colour, at=(0, 0, 0), turn=None, round=0.01, **more):
    many = len(outline)
    points = [(x, 0, z) for x, z in outline] + [(x, high, z) for x, z in outline]
    faces = [tuple(range(many)), tuple(reversed(range(many, many * 2)))] + [(k, k + many, (k + 1) % many + many, (k + 1) % many) for k in range(many)]
    return shape('slab', points, faces, colour, at, turn, min(round, high / 2.1), **more)


def rounded(w, d, r, steps=6):
    corners = ((w / 2 - r, d / 2 - r, 0), (-w / 2 + r, d / 2 - r, 1), (-w / 2 + r, -d / 2 + r, 2), (w / 2 - r, -d / 2 + r, 3))
    return [(x + math.cos((quarter + k / steps) * math.pi / 2) * r, z + math.sin((quarter + k / steps) * math.pi / 2) * r) for x, z, quarter in corners for k in range(steps + 1)]


# Turned round its upright middle, from its outline: (how far out, how high).
def lathe(outline, colour, at=(0, 0, 0), turn=None, sides=48, **more):
    points, faces = [], []
    for r, y in outline:
        points += [(math.cos(k / sides * math.tau) * r, y, math.sin(k / sides * math.tau) * r) for k in range(sides)]
    for row in range(len(outline) - 1):
        for k in range(sides):
            a, b = row * sides + k, row * sides + (k + 1) % sides
            faces.append((a, a + sides, b + sides, b))
    faces.append(tuple(range(sides)))
    faces.append(tuple(reversed(range(len(points) - sides, len(points)))))
    return shape('lathe', points, faces, colour, at, turn, **more)


def rod(r, h, colour, at=(0, 0, 0), top=None, round=0.015, **more):
    return lathe([(r, -h / 2), (r if top is None else top, h / 2)], colour, at, round=min(round, h / 2.1, r / 2), **more)


def ball(r, colour, at=(0, 0, 0), squash=1.0, sides=16, **more):
    rows = max(4, sides // 2)
    outline = [(max(0.001, math.sin(k / rows * math.pi) * r), -math.cos(k / rows * math.pi) * r * squash) for k in range(rows + 1)]
    return lathe(outline, colour, at, sides=sides, angle=180, **more)


# A tube along points. `sharp` goes straight from one to the next.
def pipe(points, r, colour, rough=0.6, steps=8, around=3, sharp=False, ring=False):
    curve = bpy.data.curves.new('pipe', 'CURVE')
    curve.dimensions, curve.bevel_depth, curve.bevel_resolution, curve.resolution_u, curve.use_fill_caps = '3D', r, around, steps, True
    line = curve.splines.new('BEZIER')
    line.bezier_points.add(len(points) - 1)
    line.use_cyclic_u = ring
    for dot, point in zip(line.bezier_points, points):
        dot.co = point
        dot.handle_left_type = dot.handle_right_type = 'VECTOR' if sharp else 'AUTO'
    curve.materials.append(paint(colour, rough))
    return stand(bpy.data.objects.new('pipe', curve))


# A cloth, or any bent sheet: where(u, v) says where each corner goes, u and v from 0 to 1. `colour` may be for each (across, along).
def sheet(where, across, along, colour, thick=0.0, at=(0, 0, 0), turn=None, **more):
    points = [where(i / across, k / along) for k in range(along + 1) for i in range(across + 1)]
    faces = [(a, a + across + 1, a + across + 2, a + 1) for k in range(along) for i in range(across) for a in (k * (across + 1) + i,)]
    made = shape('sheet', points, faces, (lambda nth: colour(nth % across, nth // across)) if callable(colour) else colour, at, turn, angle=more.pop('angle', 180), **more)
    if thick:
        solid = made.modifiers.new('thick', 'SOLIDIFY')
        solid.thickness, solid.offset = thick, 0
    return made


# Balls that run into one another, for whatever is alive or baked: (where, how large, how stretched).
def blob(balls, colour, fine=0.02, soft=6, rough=0.85):
    points, faces = [], []
    sides, rows = 20, 10
    for (x, y, z), r, (wide, high, deep) in balls:
        start = len(points)
        for row in range(rows + 1):
            up, out = -math.cos(row / rows * math.pi), max(0.001, math.sin(row / rows * math.pi))
            points += [(x + math.cos(k / sides * math.tau) * out * r * wide, y + up * r * high, z + math.sin(k / sides * math.tau) * out * r * deep) for k in range(sides)]
        for row in range(rows):
            for k in range(sides):
                a, b = start + row * sides + k, start + row * sides + (k + 1) % sides
                faces.append((a, a + sides, b + sides, b))
        faces += [tuple(start + k for k in range(sides)), tuple(start + rows * sides + k for k in reversed(range(sides)))]
    made = shape('blob', points, faces, colour, rough=rough, angle=180)
    one = made.modifiers.new('one', 'REMESH')
    one.mode, one.voxel_size, one.use_smooth_shade = 'VOXEL', fine, True
    even = made.modifiers.new('soft', 'SMOOTH')
    even.factor, even.iterations = 0.5, soft
    return made


# One leaf, bent, from where it grows.
def leaf(at, way, long, wide, lift, colour, rows=7, fall=0.42, thick=0.018):
    points, faces = [], []
    for k in range(rows + 1):
        t = k / rows
        half = wide * math.sin(math.pi * min(1, t * 0.94 + 0.06)) ** 0.8 / 2
        out, up = long * t * math.cos(lift * (1 - t * 0.7)), long * (math.sin(lift) * t - fall * t * t)
        points += [(out, up + half * 0.35, -half), (out, up, 0), (out, up + half * 0.35, half)]
    for k in range(rows):
        a = k * 3
        faces += [(a, a + 1, a + 4, a + 3), (a + 1, a + 2, a + 5, a + 4)]
    made = shape('leaf', points, faces, colour, at, spin(y=way), angle=180, rough=0.6)
    solid = made.modifiers.new('thick', 'SOLIDIFY')
    solid.thickness, solid.offset = thick, 0
    return made


def pot(colour, size=1.0, at=(0, 0, 0), earth=True):
    x, y, z = at
    lathe([(0.13 * size, 0), (0.18 * size, 0.24 * size), (0.205 * size, 0.24 * size), (0.205 * size, 0.31 * size), (0.17 * size, 0.31 * size), (0.165 * size, 0.27 * size)], colour, at, round=0.008, steps=2, sides=36)
    if earth:
        rod(0.165 * size, 0.02, '#4b342c', (x, y + 0.27 * size, z), sides=24)


def plant(at, size=1.0, pot_is=RED):
    x, y, z = at
    pot(pot_is, size, at)
    for k in range(15):
        ring = k // 5
        leaf((x, y + 0.27 * size, z), k * 2.4 + ring * 0.3, (0.52 - ring * 0.05) * size * random.uniform(0.9, 1.1), 0.17 * size, 0.7 + ring * 0.33, LEAF if k % 3 else LEAF_DARK)


# Petals round a middle, looking up.
def flower(at, r, colour, middle=GOLD, petals=6, turn=None):
    with place(at, turn):
        for k in range(petals):
            way = k / petals * math.tau
            ball(r * 0.46, colour, (math.cos(way) * r * 0.56, 0, math.sin(way) * r * 0.56), squash=0.34, sides=8 if r < 0.06 else 10)
        ball(r * 0.34, middle, (0, r * 0.1, 0), squash=0.6, sides=10)


# A tuft of grass. All of it is one shape, as there are many.
def tuft(at, high, colours, blades=6, spread=0.05):
    points, faces, shades = [], [], []
    for k in range(blades):
        way, tall = k / blades * math.tau + random.uniform(-0.5, 0.5), high * random.uniform(0.6, 1.1)
        x, z = math.cos(way) * spread * random.uniform(0.1, 1), math.sin(way) * spread * random.uniform(0.1, 1)
        lean, wide = random.uniform(0.25, 0.6) * tall, 0.014
        start = len(points)
        for t, thin in ((0, 1.0), (0.55, 0.8)):
            for side in range(3):
                turn = way + side / 3 * math.tau
                points.append((x + math.cos(way) * lean * t * t + math.cos(turn) * wide * thin, tall * t, z + math.sin(way) * lean * t * t + math.sin(turn) * wide * thin))
        points.append((x + math.cos(way) * lean, tall, z + math.sin(way) * lean))
        for side in range(3):
            a, b = start + side, start + (side + 1) % 3
            faces += [(a, a + 3, b + 3, b), (a + 3, start + 6, b + 3)]
        shades += [random.choice(colours)] * 6
    return shape('tuft', points, faces, lambda nth: shades[nth], at, angle=180)


# Small lamps on a wire that hangs between places.
def bulbs(points, colours, wire='#5b4a42', sag=0.1, each=0.13, r=0.022):
    path = []
    for start, end in zip(points, points[1:]):
        start, end = Vector(start), Vector(end)
        many = max(2, round((end - start).length / each))
        for k in range(many + (end == Vector(points[-1]))):
            t = k / many
            path.append(start.lerp(end, t) - Vector((0, sag * 4 * t * (1 - t), 0)))
    pipe([tuple(point) for point in path], 0.0055, wire, steps=2, around=0)
    for k, (x, y, z) in enumerate(path[1:-1]):
        rod(r * 0.5, r * 0.9, wire, (x, y - r * 0.4, z), round=0, sides=8)
        ball(r, colours[k % len(colours)], (x, y - r * 1.7, z), squash=1.2, sides=8, glow=1.0, lamp=True)


# Boards side by side, each with a little grain.
def planks(colours, grain, rows=7, y=0.0):
    deep = 2.8 / rows
    for k in range(rows):
        cut = random.uniform(-0.7, 0.7)
        z = -1.4 + (k + 0.5) * deep
        for left, right in ((-1.4, cut), (cut, 1.4)):
            box((right - left - 0.018, 0.05, deep - 0.018), random.choice(colours), ((left + right) / 2, y + 0.01, z), round=0.012, steps=2, rough=0.62)
            with printed():
                for _ in range(int((right - left) * 3.2)):
                    long = random.uniform(0.12, 0.4)
                    x = random.uniform(left + long / 2 + 0.05, max(left + long / 2 + 0.06, right - long / 2 - 0.05))
                    chip((long, 0.004, 0.009), grain, (x, y + 0.036, z + random.uniform(-0.38, 0.38) * deep), rough=0.62)
                for x in (left + 0.06, right - 0.06):
                    rod(0.011, 0.004, grain, (x, y + 0.036, z + deep * 0.28), round=0, sides=8)
                    rod(0.011, 0.004, grain, (x, y + 0.036, z - deep * 0.28), round=0, sides=8)


# The open end of a bin, a mug or a pot for pens, with what is in it.
def cup(r, h, colour, at=(0, 0, 0), handle=None, inside=None, rough=0.35):
    with place(at):
        lathe([(r * 0.88, 0), (r, h * 0.12), (r, h), (r * 0.88, h), (r * 0.86, h * 0.3), (0.003, h * 0.25)], colour, sides=32, round=0.004, steps=1, rough=rough)
        if inside:
            rod(r * 0.87, 0.006, inside, (0, h * 0.86, 0), round=0, sides=24, rough=0.2)
        if handle:
            pipe([(r * 0.95, h * 0.82, 0), (r * 1.6, h * 0.76, 0), (r * 1.55, h * 0.3, 0), (r * 0.95, h * 0.24, 0)], r * 0.17, handle, rough, around=2)


def tile(side, top):
    box((3, 0.52, 3), side, (0, -0.33, 0), round=0.2, steps=6)
    box((2.94, 0.12, 2.94), top, (0, -0.06, 0), round=0.055, steps=4)


# Little stitches from one place to another.
def stitches(start, end, colour, long=0.06, gap=0.05, thick=0.012):
    start, end = Vector(start), Vector(end)
    way = end - start
    many = max(1, int(way.length / (long + gap)))
    turn = way.to_track_quat('X', 'Y').to_matrix().to_4x4()
    with printed():
        for k in range(many):
            chip((long, thick, thick), colour, start + way * ((k + 0.5) / many), turn)


def rough_ground(x, z, size, high):
    return noise.noise(Vector((x * size, 3.1, z * size))) * high


def book(at, size, colour, turn=None, band=None):
    w, h, d = size
    with place(at, turn):
        chip((w * 0.94, h * 0.72, d * 0.94), '#fbf3e2', (w * 0.01, 0, 0))
        # The pages, seen from the side.
        for k in range(3):
            chip((w * 0.945, h * 0.03, d * 0.945), '#dccdb0', (w * 0.01, h * (-0.2 + k * 0.2), 0))
        for y in (-h * 0.43, h * 0.43):
            box((w, h * 0.14, d), colour, (0, y, 0), round=0.005, steps=2)
        box((h * 0.14, h, d), colour, (-w / 2, 0, 0), round=0.008, steps=2)
        if band:
            for z in (-0.32, 0.32):
                chip((h * 0.17, h * 1.01, d * 0.05), band, (-w / 2, 0, z * d))
            chip((w * 0.5, 0.004, d * 0.5), band, (0, h * 0.5, 0))
            chip((w * 0.42, 0.006, d * 0.44), colour, (0, h * 0.5, 0))
