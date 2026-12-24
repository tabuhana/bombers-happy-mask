# The first look of Home in 3D, from before the models had their detail. Blender runs it without a window:
#   blender -b --factory-startup --python town/blender/first.py -- <folder for the .glb files>
# Things named hour-hand, minute-hand and page are moved or drawn on by live.js.
# Written the way they stand in the town: x to the right, y up, z to the front.

import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from squeeze import squeeze

random.seed(7)
bpy.ops.wm.read_factory_settings(use_empty=True)

WOOD, WOOD_DARK, WOOD_LIGHT = '#a8623a', '#7d4529', '#d9a467'
CREAM, INK, RED, MINT, GOLD, TEAL = '#f7ecd6', '#352b33', '#dc5a42', '#8fd0b4', '#efbd58', '#2f7a80'
PLUM, PLUM_DARK, LEAF, LEAF_DARK, METAL = '#7c5492', '#4f3766', '#6fae68', '#4a8a58', '#cdc2b2'

# Blender's z is up and its y goes away from you.
TURN = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))


def linear(colour):
    parts = [int(colour[at:at + 2], 16) / 255 for at in (1, 3, 5)]
    return [part / 12.92 if part <= 0.04045 else ((part + 0.055) / 1.055) ** 2.4 for part in parts] + [1]


def paint(colour, rough=0.7, glow=0.0):
    name = f'{colour} {rough} {glow}'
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
    return made


def spin(x=0, y=0, z=0):
    return Matrix.Rotation(y, 4, 'Y') @ Matrix.Rotation(x, 4, 'X') @ Matrix.Rotation(z, 4, 'Z')


def shape(name, points, faces, colour, at=(0, 0, 0), turn=None, round=0.0, steps=3, smooth=0, rough=0.7, glow=0.0, angle=40):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([Vector(point) for point in points], [], faces)
    mesh.validate()
    mesh.materials.append(paint(colour, rough, glow))
    made = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(made)
    made.matrix_world = TURN @ Matrix.Translation(at) @ (turn or Matrix())
    bpy.context.view_layer.objects.active = made
    if round:
        bevel = made.modifiers.new('round', 'BEVEL')
        bevel.width, bevel.segments, bevel.limit_method, bevel.angle_limit = round, steps if round > 0.02 else min(steps, 2), 'ANGLE', math.radians(50)
    if smooth:
        more = made.modifiers.new('smooth', 'SUBSURF')
        more.levels = more.render_levels = smooth
    mesh.polygons.foreach_set('use_smooth', [True] * len(mesh.polygons))
    if not round and angle < 180:
        mesh.set_sharp_from_angle(angle=math.radians(angle))
    return made


def box(size, colour, at=(0, 0, 0), round=0.04, turn=None, taper=1.0, **more):
    w, h, d = (part / 2 for part in size)
    points = [(x * (taper if y < 0 else 1), y, z * (taper if y < 0 else 1)) for y in (-h, h) for x, z in ((-w, -d), (w, -d), (w, d), (-w, d))]
    faces = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]
    return shape('box', points, faces, colour, at, turn, min(round, w, h, d) * 0.98, **more)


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
    rows = sides // 2
    outline = [(max(0.001, math.sin(k / rows * math.pi) * r), -math.cos(k / rows * math.pi) * r * squash) for k in range(rows + 1)]
    return lathe(outline, colour, at, sides=sides, angle=180, **more)


# A tube along points.
def pipe(points, r, colour, rough=0.6):
    curve = bpy.data.curves.new('pipe', 'CURVE')
    curve.dimensions, curve.bevel_depth, curve.bevel_resolution, curve.resolution_u, curve.use_fill_caps = '3D', r, 3, 8, True
    line = curve.splines.new('BEZIER')
    line.bezier_points.add(len(points) - 1)
    for dot, point in zip(line.bezier_points, points):
        dot.co = point
        dot.handle_left_type = dot.handle_right_type = 'AUTO'
    curve.materials.append(paint(colour, rough))
    made = bpy.data.objects.new('pipe', curve)
    bpy.context.collection.objects.link(made)
    made.matrix_world = TURN
    return made


# One leaf, bent, from where it grows.
def leaf(at, way, long, wide, lift, colour):
    points, faces, rows = [], [], 7
    for k in range(rows + 1):
        t = k / rows
        half = wide * math.sin(math.pi * min(1, t * 0.94 + 0.06)) ** 0.8 / 2
        out, up = long * t * math.cos(lift * (1 - t * 0.7)), long * (math.sin(lift) * t - 0.42 * t * t)
        points += [(out, up + half * 0.35, -half), (out, up, 0), (out, up + half * 0.35, half)]
    for k in range(rows):
        a = k * 3
        faces += [(a, a + 1, a + 4, a + 3), (a + 1, a + 2, a + 5, a + 4)]
    made = shape('leaf', points, faces, colour, at, spin(y=way), angle=180, rough=0.6)
    thick = made.modifiers.new('thick', 'SOLIDIFY')
    thick.thickness, thick.offset = 0.018, 0
    return made


def plant(at, size=1.0, pot=RED):
    x, y, z = at
    lathe([(0.13 * size, 0), (0.18 * size, 0.24 * size), (0.205 * size, 0.24 * size), (0.205 * size, 0.31 * size), (0.17 * size, 0.31 * size), (0.165 * size, 0.27 * size)], pot, at, round=0.008, steps=2)
    rod(0.165 * size, 0.02, '#4b342c', (x, y + 0.27 * size, z))
    for k in range(15):
        ring = k // 5
        leaf((x, y + 0.27 * size, z), k * 2.4 + ring * 0.3, (0.52 - ring * 0.05) * size * random.uniform(0.9, 1.1), 0.17 * size, 0.7 + ring * 0.33, LEAF if k % 3 else LEAF_DARK)


def tile(side, top):
    box((3, 0.52, 3), side, (0, -0.33, 0), round=0.2, steps=6)
    box((2.94, 0.12, 2.94), top, (0, -0.06, 0), round=0.055, steps=4)


def planks(colours):
    for k in range(7):
        cut = random.uniform(-0.6, 0.6)
        z = -1.2 + k * 0.4
        for left, right in ((-1.4, cut), (cut, 1.4)):
            box((right - left - 0.018, 0.05, 0.382), random.choice(colours), ((left + right) / 2, 0.01, z), round=0.012, steps=2, rough=0.62)


def book(at, size, colour, turn=None):
    w, h, d = size
    where = Matrix.Translation(at) @ (turn or Matrix())
    box((w * 0.94, h * 0.72, d * 0.94), '#fbf3e2', where @ Vector((w * 0.01, 0, 0)), round=0.004, turn=turn, steps=1)
    for y in (-h * 0.43, h * 0.43):
        box((w, h * 0.14, d), colour, where @ Vector((0, y, 0)), round=0.005, turn=turn, steps=2)
    box((h * 0.14, h, d), colour, where @ Vector((-w / 2, 0, 0)), round=0.008, turn=turn, steps=2)


def desk():
    tile(WOOD_DARK, '#b07c4c')
    planks(['#d9a467', '#d29a5b', '#dfae74', '#cf9558'])
    # A round rug under the chair.
    lathe([(0.86, 0), (0.86, 0.035)], TEAL, (0.05, 0.035, 0.42), round=0.015, sides=72)
    lathe([(0.7, 0), (0.7, 0.012)], CREAM, (0.05, 0.068, 0.42), round=0.005, sides=72)
    lathe([(0.64, 0), (0.64, 0.012)], TEAL, (0.05, 0.074, 0.42), round=0.005, sides=72)
    box((2.36, 0.11, 0.98), WOOD, (0, 1.03, -0.8), round=0.035)
    for x, z in ((-1.06, -1.16), (-1.06, -0.44)):
        rod(0.045, 0.96, WOOD_DARK, (x, 0.51, z), top=0.065)
    box((0.66, 0.92, 0.84), WOOD, (0.78, 0.53, -0.8), round=0.03)
    for k in range(3):
        box((0.56, 0.24, 0.04), '#b97146', (0.78, 0.82 - k * 0.28, -0.37), round=0.018)
        ball(0.034, GOLD, (0.78, 0.82 - k * 0.28, -0.335), rough=0.35)
    # The screen, with a page on it.
    box((1.06, 0.68, 0.07), CREAM, (-0.4, 1.62, -0.98), round=0.032, steps=4)
    box((0.95, 0.56, 0.02), '#24505a', (-0.4, 1.635, -0.945), round=0.008, rough=0.3)
    for k, long in enumerate((0.34, 0.6, 0.5, 0.56, 0.3)):
        box((long, 0.035, 0.01), GOLD if k == 0 else '#bfe0d6', (-0.8 + long / 2, 1.82 - k * 0.085, -0.932), round=0.004, steps=2, glow=0.35)
    box((0.1, 0.24, 0.05), METAL, (-0.4, 1.2, -1.0), round=0.015)
    lathe([(0.2, 0), (0.2, 0.025), (0.06, 0.04)], METAL, (-0.4, 1.085, -0.98), round=0.008)
    box((0.74, 0.035, 0.25), CREAM, (-0.42, 1.105, -0.56), round=0.015)
    for row in range(4):
        for k in range(11):
            box((0.052, 0.022, 0.044), RED if (row, k) == (0, 0) else '#fffaf0' if row < 3 else METAL, (-0.72 + k * 0.0605, 1.128, -0.643 + row * 0.054), round=0.007, steps=2)
    ball(0.055, CREAM, (0.1, 1.09, -0.55), squash=0.6)
    # An open notebook with a pen across it.
    for side in (-1, 1):
        box((0.3, 0.035, 0.42), '#fdf6e6', (0.62 + side * 0.148, 1.12, -0.62), round=0.01, turn=spin(z=side * 0.06), steps=2)
    box((0.64, 0.02, 0.46), RED, (0.62, 1.095, -0.62), round=0.008)
    for k in range(5):
        box((0.2, 0.004, 0.008), '#a9b8c4', (0.48, 1.143, -0.75 + k * 0.06), round=0.001, steps=1)
    pipe([(0.68, 1.165, -0.5), (0.86, 1.165, -0.74)], 0.014, TEAL)
    # A lamp, a mug and a few books.
    lathe([(0.13, 0), (0.13, 0.03), (0.03, 0.05)], GOLD, (1.02, 1.085, -1.1), round=0.01)
    pipe([(1.02, 1.12, -1.1), (1.06, 1.38, -1.14), (0.98, 1.62, -1.08)], 0.018, GOLD)
    lathe([(0.17, -0.09), (0.075, 0.08), (0.03, 0.1)], GOLD, (0.95, 1.63, -1.02), turn=spin(x=0.35, z=-0.3), round=0.008)
    ball(0.06, '#fff1c4', (0.945, 1.555, -0.99), glow=1.0)
    lathe([(0.062, 0), (0.07, 0.14), (0.058, 0.14), (0.054, 0.03)], MINT, (0.24, 1.09, -0.86), round=0.005)
    pipe([(0.305, 1.2, -0.86), (0.36, 1.18, -0.86), (0.3, 1.12, -0.86)], 0.011, MINT)
    book((-1.02, 1.12, -0.86), (0.3, 0.07, 0.4), TEAL, spin(y=0.15))
    book((-1.02, 1.185, -0.86), (0.27, 0.06, 0.36), RED, spin(y=-0.1))
    book((-1.01, 1.24, -0.86), (0.24, 0.05, 0.32), GOLD, spin(y=0.3))
    # The chair.
    for k in range(5):
        way = k / 5 * math.tau + 0.3
        pipe([(0.05, 0.17, 0.4), (0.05 + math.cos(way) * 0.17, 0.15, 0.4 + math.sin(way) * 0.17), (0.05 + math.cos(way) * 0.3, 0.12, 0.4 + math.sin(way) * 0.3)], 0.022, INK)
        ball(0.035, INK, (0.05 + math.cos(way) * 0.31, 0.115, 0.4 + math.sin(way) * 0.31), sides=16)
    rod(0.03, 0.4, METAL, (0.05, 0.36, 0.4))
    box((0.56, 0.13, 0.54), RED, (0.05, 0.61, 0.4), round=0.06, steps=5)
    pipe([(0.05, 0.56, 0.6), (0.09, 0.66, 0.74), (0.1, 0.92, 0.75)], 0.024, INK)
    box((0.52, 0.46, 0.11), RED, (0.09, 1.02, 0.7), round=0.052, turn=spin(y=0.12, x=0.1), steps=5)
    plant((1.12, 0.035, 0.98), 1.25, '#e9d9bd')


def television():
    tile(PLUM_DARK, PLUM)
    # The rug.
    box((2.5, 0.04, 2.2), GOLD, (0, 0.02, 0.12), round=0.018)
    box((2.32, 0.02, 2.02), CREAM, (0, 0.04, 0.12), round=0.008)
    box((2.22, 0.02, 1.92), '#6b4582', (0, 0.046, 0.12), round=0.008)
    # The low cupboard under it.
    for x in (-0.85, 0.85):
        for z in (-1.15, -0.72):
            rod(0.03, 0.16, WOOD_DARK, (x, 0.09, z), top=0.045)
    box((2.06, 0.46, 0.72), WOOD, (0, 0.4, -0.94), round=0.035)
    for x in (-0.66, 0.66):
        box((0.6, 0.34, 0.03), '#b97146', (x, 0.4, -0.58), round=0.012)
        ball(0.03, GOLD, (x - math.copysign(0.2, x), 0.4, -0.55), rough=0.35)
    box((0.6, 0.34, 0.03), INK, (0, 0.4, -0.585), round=0.01)
    box((0.42, 0.1, 0.12), '#5a5168', (0, 0.32, -0.55), round=0.02)
    ball(0.018, RED, (0.15, 0.33, -0.488), glow=1.0)
    # The television.
    box((1.36, 1.04, 0.62), MINT, (0, 1.2, -0.95), round=0.15, steps=7)
    box((0.7, 0.62, 0.2), '#77b89d', (0, 1.2, -1.24), round=0.08, steps=4)
    box((1.0, 0.8, 0.08), CREAM, (-0.13, 1.2, -0.66), round=0.036, steps=4)
    box((0.88, 0.68, 0.06), INK, (-0.13, 1.2, -0.635), round=0.028, steps=4)
    # A little game on it: a hill, the sun and somebody who jumps.
    box((0.8, 0.6, 0.02), '#79c4d8', (-0.13, 1.2, -0.61), round=0.008, glow=0.45)
    box((0.8, 0.15, 0.024), LEAF, (-0.13, 0.975, -0.609), round=0.008, glow=0.35)
    rod(0.07, 0.012, '#ffe28a', (0.13, 1.38, -0.6), turn=spin(x=math.pi / 2), glow=0.8)
    for x, y, w in ((-0.38, 1.13, 0.16), (0.12, 1.18, 0.2)):
        box((w, 0.045, 0.02), WOOD_LIGHT, (x, y, -0.6), round=0.006, glow=0.3)
    box((0.07, 0.09, 0.02), RED, (-0.14, 1.27, -0.597), round=0.012, glow=0.5)
    box((0.16, 0.1, 0.02), '#ffffff', (-0.36, 1.4, -0.603), round=0.009, glow=0.4)
    for y, r in ((1.42, 0.062), (1.24, 0.062)):
        rod(r, 0.06, CREAM, (0.53, y, -0.63), turn=spin(x=math.pi / 2))
        box((0.014, 0.05, 0.01), INK, (0.53, y + 0.02, -0.598), round=0.003, steps=1)
    for k in range(4):
        box((0.13, 0.016, 0.02), '#5d9c83', (0.53, 1.08 - k * 0.045, -0.637), round=0.006, steps=2)
    lathe([(0.12, 0), (0.09, 0.05)], INK, (0, 1.72, -0.95), round=0.015)
    for x in (-1, 1):
        pipe([(x * 0.03, 1.75, -0.95), (x * 0.36, 2.26, -0.98)], 0.012, METAL)
        ball(0.036, RED, (x * 0.365, 2.27, -0.98), sides=16)
    # The controller, on its wire.
    pipe([(0.0, 0.3, -0.5), (0.05, 0.08, -0.25), (0.5, 0.075, -0.05), (0.72, 0.075, 0.3), (0.42, 0.11, 0.52)], 0.014, INK)
    lay = spin(y=0.4)
    on = lambda x, y, z: tuple(Matrix.Translation((0.36, 0.13, 0.68)) @ lay @ Vector((x, y, z)))
    box((0.56, 0.1, 0.27), CREAM, on(0, 0, 0), round=0.045, turn=lay, steps=5)
    for x in (-0.22, 0.22):
        ball(0.12, CREAM, on(x, -0.005, 0.07), squash=0.55)
    box((0.13, 0.03, 0.042), INK, on(-0.17, 0.055, -0.01), round=0.008, turn=lay)
    box((0.042, 0.03, 0.13), INK, on(-0.17, 0.055, -0.01), round=0.008, turn=lay)
    for x, z, colour in ((0.12, 0.0, RED), (0.22, 0.0, TEAL), (0.17, -0.05, GOLD), (0.17, 0.05, MINT)):
        rod(0.027, 0.03, colour, on(x, 0.055, z), round=0.008, sides=20)
    # Something soft to sit on, and a bowl.
    lathe([(0.36, 0), (0.45, 0.05), (0.48, 0.15), (0.45, 0.25), (0.36, 0.3), (0.1, 0.285)], RED, (-0.72, 0.05, 0.55), round=0.03, steps=3, angle=180)
    for y in (0.07, 0.23):
        lathe([(0.44, 0), (0.475, 0.012), (0.44, 0.024)], '#f08a6c', (-0.72, 0.05 + y, 0.55), round=0.004, steps=1)
    ball(0.045, '#b8432f', (-0.72, 0.335, 0.55), squash=0.5)
    lathe([(0.09, 0), (0.17, 0.1), (0.155, 0.1), (0.13, 0.07)], TEAL, (0.98, 0.055, 0.95), round=0.006)
    for k in range(16):
        ball(0.035, '#fbe7ad' if k % 3 else '#fff6dc', (0.98 + math.cos(k * 2.4) * 0.028 * math.sqrt(k), 0.165 - k * 0.0018, 0.95 + math.sin(k * 2.4) * 0.028 * math.sqrt(k)), sides=10)
    plant((1.2, 0.0, -1.1), 0.9, GOLD)


def record_player():
    tile('#b5782a', '#efc062')
    planks(['#f0c46b', '#ebbb5d', '#f3cb79', '#e8b656'])
    # The cupboard it stands on, with the records in it.
    for x in (-1.12, 0.5):
        for z in (-1.1, -0.28):
            rod(0.032, 0.2, WOOD_DARK, (x, 0.12, z), top=0.05)
    box((1.9, 0.07, 1.06), WOOD, (-0.3, 0.25, -0.7), round=0.025)
    box((1.9, 0.07, 1.06), WOOD, (-0.3, 0.85, -0.7), round=0.025)
    for x in (-1.21, -0.3, 0.61):
        box((0.07, 0.6, 1.02), WOOD, (x, 0.55, -0.7), round=0.015)
    box((1.8, 0.56, 0.04), WOOD_DARK, (-0.3, 0.55, -1.18), round=0.01)
    colours = [TEAL, RED, CREAM, GOLD, PLUM, MINT, '#e58f5a', INK]
    for left in (-1.15, -0.24):
        x = left
        for k in range(13):
            wide = random.uniform(0.042, 0.066)
            box((wide * 0.86, 0.5 + random.uniform(-0.02, 0.015), 0.8), random.choice(colours), (x + wide / 2, 0.545, -0.67 + random.uniform(-0.02, 0.05)), round=0.006, steps=1)
            x += wide
            if x > left + 0.77:
                break
    # The player.
    box((1.22, 0.17, 0.92), WOOD_DARK, (-0.42, 0.99, -0.7), round=0.035, steps=4)
    box((1.16, 0.02, 0.86), CREAM, (-0.42, 1.08, -0.7), round=0.008)
    rod(0.4, 0.03, METAL, (-0.56, 1.1, -0.7), sides=72, rough=0.35)
    grooves = [(0.385, 0.0)]
    r = 0.385
    while r > 0.16:
        grooves += [(r, 0.02), (r - 0.012, 0.02), (r - 0.015, 0.0165), (r - 0.018, 0.02)]
        r -= 0.03
    lathe(grooves + [(0.15, 0.02)], '#201d27', (-0.56, 1.115, -0.7), sides=72, rough=0.28, angle=20)
    rod(0.14, 0.012, RED, (-0.56, 1.138, -0.7), round=0.004)
    rod(0.075, 0.012, CREAM, (-0.56, 1.142, -0.7), round=0.004)
    rod(0.014, 0.06, METAL, (-0.56, 1.16, -0.7), round=0.006, rough=0.3)
    rod(0.075, 0.07, METAL, (0.03, 1.12, -1.0), rough=0.35)
    rod(0.03, 0.12, INK, (0.03, 1.17, -1.0))
    pipe([(0.03, 1.21, -1.08), (0.03, 1.215, -0.9), (0.01, 1.2, -0.62), (-0.18, 1.175, -0.46)], 0.017, METAL, 0.3)
    box((0.07, 0.035, 0.11), RED, (-0.2, 1.165, -0.445), round=0.012, turn=spin(y=-0.95))
    for k, colour in enumerate((RED, METAL)):
        rod(0.036, 0.035, colour, (0.02 + k * 0.09, 1.105, -0.34), round=0.01, sides=24)
    # Two loudspeakers.
    for x, y, z, way in ((1.08, 0.63, -0.86, -0.25), (-1.05, 0.63, 0.55, 0.45)):
        lay = spin(y=way)
        on = lambda dx, dy, dz: tuple(Matrix.Translation((x, y, z)) @ lay @ Vector((dx, dy, dz)))
        box((0.52, 1.1, 0.46), WOOD_DARK, on(0, -0.02, 0), round=0.035, turn=lay, steps=4)
        box((0.45, 1.02, 0.03), INK, on(0, -0.02, 0.225), round=0.012, turn=lay)
        for dy, r in ((-0.22, 0.175), (0.24, 0.1)):
            facing = lay @ spin(x=math.pi / 2)
            lathe([(r, 0), (r, 0.03), (r * 0.86, 0.036), (r * 0.8, 0.02), (r * 0.4, -0.015)], '#5b5266', on(0, dy, 0.235), turn=facing, round=0.004, steps=2)
            ball(r * 0.34, GOLD, on(0, dy, 0.24), squash=0.7, rough=0.35)
    # A sleeve against the cupboard, and headphones on the floor.
    lay = spin(x=-0.24)
    box((0.62, 0.62, 0.03), TEAL, (0.1, 0.34, -0.02), round=0.006, turn=lay, steps=1)
    rod(0.2, 0.01, GOLD, (0.1, 0.36, 0.005), turn=lay @ spin(x=math.pi / 2), round=0.003, sides=48)
    box((0.62, 0.14, 0.01), CREAM, (0.1, 0.145, 0.05), round=0.003, turn=lay, steps=1)
    pipe([(0.5, 0.1, 0.92), (0.53, 0.34, 0.74), (0.72, 0.44, 0.7), (0.91, 0.34, 0.74), (0.94, 0.1, 0.92)], 0.026, INK)
    for x in (-1, 1):
        lathe([(0.115, -0.04), (0.125, 0.0), (0.1, 0.05)], RED, (0.72 + x * 0.21, 0.13, 0.9), turn=spin(z=-x * math.pi / 2), round=0.015)
        lathe([(0.1, -0.035), (0.1, 0.02)], INK, (0.72 + x * 0.15, 0.13, 0.9), turn=spin(z=-x * math.pi / 2), round=0.02)


def clock():
    facing = spin(x=math.pi / 2)
    lathe([(0.7, -0.1), (0.76, -0.02), (0.76, 0.06), (0.7, 0.1), (0.63, 0.1), (0.62, -0.03)], WOOD, turn=facing, round=0.02, sides=96)
    lathe([(0.63, 0), (0.63, 0.03)], '#fdf6e8', turn=facing, round=0.004, sides=96)
    for hour in range(12):
        way = hour / 12 * math.tau
        long = 0.05 if hour % 3 else 0.12
        r = 0.55 - long / 2
        box((0.034 if hour % 3 else 0.05, long, 0.018), TEAL if hour % 3 else INK, (math.sin(way) * r, math.cos(way) * r, 0.036), round=0.008, turn=spin(z=-way), steps=2)


def hands():
    made = []
    for name, long, wide, z in (('hour-hand', 0.33, 0.062, 0.062), ('minute-hand', 0.49, 0.042, 0.084)):
        points = [(-wide / 2, -0.08), (wide / 2, -0.08), (wide * 0.42, long * 0.8), (0, long), (-wide * 0.42, long * 0.8)]
        both = [(x, y, -0.008) for x, y in points] + [(x, y, 0.008) for x, y in points]
        faces = [(4, 3, 2, 1, 0), (5, 6, 7, 8, 9)] + [(k, (k + 1) % 5, (k + 1) % 5 + 5, k + 5) for k in range(5)]
        made.append((name, z, [shape(name, both, faces, INK, round=0.005, steps=2)]))
    made[1][2].append(rod(0.05, 0.03, RED, (0, 0, 0.012), turn=spin(x=math.pi / 2), round=0.01))
    return made


def calendar():
    box((1.36, 2.02, 0.03), '#e9dcc4', (0, 0, -0.012), round=0.008)
    for k in range(3):
        box((1.36 - k * 0.006, 1.47, 0.01), '#fbf4e6', (0, -0.27 + k * 0.004, 0.006 + k * 0.008), round=0.003, steps=1)
    # The picture over it: hills by the water, and the sun.
    box((1.36, 0.54, 0.03), '#8fc7cf', (0, 0.74, 0.006), round=0.008)
    rod(0.11, 0.012, '#ffd978', (0.32, 0.82, 0.024), turn=spin(x=math.pi / 2), round=0.003)
    for shade, high, wave, z in (('#5b9aa3', 0.13, 3.1, 0.022), (TEAL, 0.06, 4.4, 0.029), ('#1f5a62', -0.03, 5.6, 0.036)):
        line = [(-0.68 + k * 0.068, 0.6 + high + 0.055 * math.sin(k * 0.068 * wave * 1.7 + wave) + 0.02 * math.sin(k * wave)) for k in range(21)]
        flat = [(-0.68, 0.475)] + line + [(0.68, 0.475)]
        flat.reverse()
        many = len(flat)
        shape('hill', [(x, y, z) for x, y in flat] + [(x, y, z - 0.012) for x, y in flat], [tuple(range(many)), tuple(reversed(range(many, many * 2)))] + [(k, k + many, (k + 1) % many + many, (k + 1) % many) for k in range(many)], shade)
    rod(0.05, 1.52, WOOD, (0, 1.02, 0.01), turn=spin(z=math.pi / 2), round=0.02)
    rod(0.035, 1.46, WOOD, (0, -1.02, 0.0), turn=spin(z=math.pi / 2), round=0.015)
    pipe([(-0.5, 1.05, 0), (0, 1.3, -0.02), (0.5, 1.05, 0)], 0.01, INK)
    ball(0.03, GOLD, (0, 1.3, -0.01), sides=16)


def page():
    w, h = 1.3 / 2, 1.42 / 2
    mesh = shape('page', [(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [(0, 1, 2, 3)], '#ffffff', rough=0.9)
    around = mesh.data.uv_layers.new(name='UVMap')
    for corner, uv in enumerate(((0, 0), (1, 0), (1, 1), (0, 1))):
        around.data[corner].uv = uv
    return mesh


# Everything that isn't one yet becomes one object under that name.
def join(name, things):
    bpy.ops.object.select_all(action='DESELECT')
    for thing in things:
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.convert(target='MESH')
    bpy.ops.object.join()
    made = bpy.context.view_layer.objects.active
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    made.name = made.data.name = name
    return made


def make(name, build):
    before = set(bpy.data.objects)
    build()
    made = join(name, [thing for thing in bpy.data.objects if thing not in before])
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode='OBJECT')
    return made


# How much of the sky each corner sees, kept in the model, so things sit on the ground softly.
def shade(made):
    bpy.ops.object.select_all(action='DESELECT')
    made.select_set(True)
    bpy.context.view_layer.objects.active = made
    # Big flat faces need corners in their middle to be shaded there.
    bpy.ops.object.mode_set(mode='EDIT')
    for longest in (0.7, 0.36, 0.2):
        bpy.ops.mesh.select_all(action='SELECT')
        bpy.ops.mesh.quads_convert_to_tris()
        edit = bmesh.from_edit_mesh(made.data)
        long = [edge for edge in edit.edges if edge.calc_length() > longest]
        bmesh.ops.subdivide_edges(edit, edges=long, cuts=1)
        bmesh.update_edit_mesh(made.data)
    bpy.ops.object.mode_set(mode='OBJECT')
    kept = made.data.color_attributes.new(name='shade', type='BYTE_COLOR', domain='CORNER')
    made.data.color_attributes.active_color = kept
    made.data.color_attributes.render_color_index = 0
    for other in bpy.data.objects:
        other.hide_render = other is not made
    bpy.ops.object.bake(type='AO', target='VERTEX_COLORS')
    # Every corner of a point gets the same, or the edges look dotted. Never quite black, and a little warm.
    mesh = made.data
    sums = [[0.0, 0] for _ in mesh.vertices]
    for corner, loop in zip(kept.data, mesh.loops):
        sums[loop.vertex_index][0] += corner.color[0]
        sums[loop.vertex_index][1] += 1
    for corner, loop in zip(kept.data, mesh.loops):
        light, many = sums[loop.vertex_index]
        seen = min(1.0, light / many * 1.12)
        corner.color = [0.42 + 0.58 * seen, 0.36 + 0.64 * seen, 0.38 + 0.62 * seen, 1]


scene = bpy.context.scene
scene.render.engine = 'CYCLES'
scene.cycles.device = 'CPU'
scene.cycles.samples = 48
world = bpy.data.worlds.new('world')
world.light_settings.distance = 1.1
scene.world = world

for name, build in (('desk', desk), ('television', television), ('record-player', record_player), ('clock', clock), ('calendar', calendar)):
    made = make(name, build)
    # What hangs in the air has nothing round it to be shaded by.
    if name not in ('clock', 'calendar'):
        shade(made)
    # Flat sides look flat, right up to their round corners.
    made.modifiers.new('flat', 'WEIGHTED_NORMAL').keep_sharp = True
    if name == 'clock':
        for hand, z, things in hands():
            moved = join(hand, things)
            moved.parent = made
            moved.location = (0, -z, 0)
    if name == 'calendar':
        sheet = page()
        sheet = join('page', [sheet])
        sheet.parent = made
        sheet.location = (0, -0.03, -0.26)
    print(f'[town] {name}: {len(made.data.polygons)} faces')

for made in [thing for thing in bpy.data.objects if not thing.parent]:
    bpy.ops.object.select_all(action='DESELECT')
    for thing in (made, *made.children):
        thing.select_set(True)
        # Nothing has a picture round it but what live.js draws on.
        while thing.name != 'page' and thing.data.uv_layers:
            thing.data.uv_layers.remove(thing.data.uv_layers[0])
    file = os.path.join(sys.argv[sys.argv.index('--') + 1], f'{made.name}.glb')
    bpy.ops.export_scene.gltf(
        filepath=file, export_format='GLB', export_yup=True, export_apply=True, use_selection=True,
        export_animations=False, export_vertex_color='ACTIVE', export_all_vertex_colors=False, export_active_vertex_color_when_no_material=True,
    )
    squeeze(file)
