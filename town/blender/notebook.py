# The Notebook: a notebook lying open on a patchwork blanket, and a cat that sleeps on the books beside it.

from shapes import *

PATCHES = ['#3f6f8f', '#e9d9bd', '#5a8f9c', '#d9765f', '#2f536f', '#efc779']
HALF, DEEP = 0.78, 1.16


COLUMNS = 14


# How high the page lies, from the fold to its outer side.
def bend(s):
    return 0.045 + 0.1 * math.sin(math.pi * min(1, s * 1.7 + 0.03)) ** 0.7 * (1 - s * 0.35) + 0.035 * (1 - s)


# The same between the corners it is made of.
def rise(s):
    at = min(COLUMNS - 1, int(s * COLUMNS))
    return bend(at / COLUMNS) + (bend((at + 1) / COLUMNS) - bend(at / COLUMNS)) * (s * COLUMNS - at)


def on_page(side, s, t, up=0.0):
    return (side * s * HALF, 0.059 + rise(s) + up, (t - 0.5) * DEEP)


# Written by hand: words of small waves.
def writing(side, t, start, end, colour, r=0.0062):
    s = start
    while s < end - 0.05:
        long = min(random.uniform(0.09, 0.22), end - s)
        many = max(3, int(long / 0.022))
        pipe([on_page(side, s + long * k / many if side > 0 else 1 - (s + long * k / many), t + (0.0075 if k % 2 else -0.0075) * random.uniform(0.5, 1.4), 0.004) for k in range(many + 1)], r, colour, steps=2, around=0)
        s += long + 0.045


def notebook():
    # The cover, its pages one on another, and the ribbon.
    for side in (-1, 1):
        box((0.86, 0.035, 1.28), '#b8432f', (side * 0.43, 0.03, 0), round=0.014)
        for corner in (-1, 1):
            chip((0.13, 0.04, 0.13), GOLD, (side * 0.79, 0.031, corner * 0.57), spin(y=0))
    for layer in range(5):
        share = (layer + 1) / 5
        for side in (-1, 1):
            sheet(lambda u, v: (side * u * (HALF - (4 - layer) * 0.006), 0.05 + rise(u) * share, (v - 0.5) * (DEEP - (4 - layer) * 0.008)), COLUMNS, 6, PAPER if layer % 2 == 0 else '#eadcc0', thick=0.016)
    pipe([(0.0, 0.17, -0.58), (0.0, 0.115, 0.0), (0.02, 0.12, 0.56), (0.05, 0.03, 0.72), (0.13, 0.012, 0.86)], 0.013, GOLD, around=1)
    with printed():
        pages()


def pages():
    # Left: a title, a small painting of hills, and some lines.
    writing(-1, 0.1, 0.1, 0.62, '#b8432f', 0.009)
    for colour, tall, wave, t in (('#a9d3d8', 0.27, 2.0, 0.47), ('#7fb58a', 0.17, 6.1, 0.475), ('#4a8a58', 0.09, 4.2, 0.48)):
        edge = [(k / COLUMNS / 2, t - tall * (0.75 + 0.25 * math.sin(k / COLUMNS / 2 * wave * 2 + wave))) for k in range(3, 26)]
        points = [on_page(-1, 1 - s, top, 0.003 + (0.48 - tall) * 0.012) for s, top in edge] + [on_page(-1, 1 - s, t, 0.003 + (0.48 - tall) * 0.012) for s, _ in edge]
        shape('hills', points, [(k, k + 23, k + 24, k + 1) for k in range(22)], colour, angle=180)
    x, y, z = on_page(-1, 0.32, 0.225, 0.006)
    rod(0.045, 0.006, '#f0a35a', (x, y, z), round=0, sides=20)
    for k in range(6):
        writing(-1, 0.57 + k * 0.066, 0.1, 0.9 if k % 3 < 2 else 0.55, '#4b5a72')
    # Right: a list, some of it done.
    writing(1, 0.1, 0.12, 0.5, '#2f7a80', 0.009)
    for k in range(6):
        t = 0.2 + k * 0.075
        for a, b in (((0.12, -0.02), (0.18, -0.02)), ((0.18, -0.02), (0.18, 0.02)), ((0.18, 0.02), (0.12, 0.02)), ((0.12, 0.02), (0.12, -0.02))):
            pipe([on_page(1, a[0], t + a[1], 0.004), on_page(1, b[0], t + b[1], 0.004)], 0.005, INK, steps=1, around=0, sharp=True)
        if k < 4:
            pipe([on_page(1, 0.13, t, 0.008), on_page(1, 0.15, t + 0.016, 0.008), on_page(1, 0.2, t - 0.032, 0.01)], 0.009, RED, steps=2, around=1, sharp=True)
        writing(1, t, 0.25, random.uniform(0.6, 0.88), '#4b5a72')
    # A photo stuck in with tape: a lake and a small boat.
    x, y, z = on_page(1, 0.64, 0.82, 0.014)
    with place((x, y, z), spin(z=math.atan2(rise(0.86) - rise(0.42), 0.44 * HALF)) @ spin(y=0.12)):
        chip((0.4, 0.008, 0.36), '#fffdf7')
        chip((0.35, 0.01, 0.15), SKY, (0, 0.001, -0.075))
        chip((0.35, 0.01, 0.12), TEAL, (0, 0.001, 0.06))
        slab([(-0.17, -0.02), (-0.09, -0.09), (0.0, -0.03), (0.08, -0.12), (0.17, -0.02)][::-1], 0.011, LEAF_DARK, (0, 0, 0.02), round=0)
        slab([(-0.05, 0.05), (0.06, 0.05), (0.04, 0.08), (-0.03, 0.08)][::-1], 0.013, RED, round=0)
        slab([(0.0, 0.045), (0.0, -0.04), (0.045, 0.045)], 0.013, '#fffdf7', round=0)
        chip((0.17, 0.012, 0.06), '#e9c98a', (0.0, 0.004, -0.18), spin(y=0.2))


def pen():
    with place((0, 0, 0), spin(z=math.pi / 2)):
        lathe([(0.004, -0.4), (0.022, -0.31), (0.026, -0.29)], GOLD, rough=0.3, sides=16)
        lathe([(0.026, -0.29), (0.036, -0.2), (0.04, -0.05), (0.038, 0.05)], TEAL, rough=0.35, sides=24, angle=180)
        rod(0.043, 0.03, GOLD, (0, 0.05, 0), rough=0.3, sides=24)
        lathe([(0.041, 0.06), (0.042, 0.3), (0.03, 0.38), (0.012, 0.4)], '#24505a', rough=0.35, sides=24)
        box((0.012, 0.22, 0.02), GOLD, (0.05, 0.24, 0), round=0.004, rough=0.3)


# Asleep, curled up, its tail round its nose.
def cat():
    fur, light, dark = '#e8a05a', '#fbe9cf', '#c9763a'
    blob([((0, 0.15, 0), 0.25, (1.1, 0.68, 0.9)), ((-0.12, 0.16, -0.02), 0.2, (1, 0.85, 1)), ((0.12, 0.13, 0.08), 0.17, (1, 0.8, 1))], fur, soft=10)
    # Its head on its paws.
    blob([((0.2, 0.17, 0.13), 0.135, (1.08, 0.92, 1)), ((0.27, 0.135, 0.2), 0.062, (1.2, 0.8, 1))], fur, fine=0.013, soft=5)
    blob([((0.285, 0.125, 0.225), 0.052, (1.2, 0.72, 0.9)), ((0.26, 0.09, 0.17), 0.055, (1.1, 0.7, 1.2))], light, fine=0.011, soft=3)
    for x, z, lean in ((0.115, 0.17, 0.35), (0.255, 0.045, -0.35)):
        with place((x, 0.27, z), spin(x=0.1, y=-0.8, z=lean * 0.8)):
            lathe([(0.055, 0), (0.035, 0.05), (0.003, 0.095)], fur, sides=14, angle=180)
            lathe([(0.036, 0.004), (0.022, 0.045), (0.002, 0.075)], PINK, (0, 0, 0.022), sides=12, angle=180)
    pipe([(-0.24, 0.1, 0.05), (-0.2, 0.08, 0.2), (0.0, 0.075, 0.275), (0.17, 0.07, 0.29), (0.27, 0.065, 0.27)], 0.047, fur, around=5)
    ball(0.051, light, (0.285, 0.065, 0.265), sides=14)
    # Stripes over its back.
    for k in range(5):
        x = -0.26 + k * 0.085
        reach = math.sqrt(max(0.05, 1 - (x / 0.31) ** 2))
        pipe([(x, 0.155 + 0.165 * reach * math.cos(a), 0.225 * reach * math.sin(a)) for a in (-0.75, -0.35, 0.0, 0.35, 0.75)], 0.016, dark, around=2)
    # Eyes shut, and a nose.
    with place((0.2, 0.17, 0.13), spin(y=0.8)):
        for x in (-0.06, 0.06):
            pipe([(x - 0.026, 0.022, 0.122), (x, 0.008, 0.131), (x + 0.026, 0.022, 0.122)], 0.007, INK, steps=4, around=1)
        ball(0.014, '#d9765f', (0, -0.008, 0.165), squash=0.7, sides=10)
        for x in (-1, 1):
            for lift in (0.0, 0.022):
                pipe([(x * 0.05, -0.02 + lift * 0.5, 0.145), (x * 0.15, -0.025 + lift, 0.14)], 0.0032, '#fff8ea', steps=1, around=0)


def ink_bottle():
    lathe([(0.12, 0), (0.135, 0.03), (0.135, 0.13), (0.06, 0.17), (0.055, 0.2)], '#31425f', round=0.012, steps=2, rough=0.18, sides=8, angle=30)
    rod(0.068, 0.07, INK, (0, 0.235, 0), sides=24)
    for k in range(16):
        way = k / 16 * math.tau
        chip((0.006, 0.055, 0.012), '#5a4d59', (math.cos(way) * 0.069, 0.235, math.sin(way) * 0.069), spin(y=-way))
    with place((0, 0.08, 0), spin(y=math.pi / 8)):
        chip((0.1, 0.075, 0.01), PAPER, (0, 0, 0.126))
        chip((0.06, 0.012, 0.012), RED, (0, 0.012, 0.127))
        chip((0.07, 0.006, 0.012), INK, (0, -0.014, 0.127))


def candle():
    lathe([(0.17, 0.0), (0.2, 0.035), (0.185, 0.035), (0.15, 0.015), (0.09, 0.015), (0.09, 0.06), (0.075, 0.06)], GOLD, rough=0.32, round=0.004, steps=1)
    pipe([(0.185, 0.03, 0.02), (0.28, 0.06, 0.03), (0.28, 0.07, -0.03), (0.185, 0.03, -0.02)], 0.013, GOLD, 0.32)
    lathe([(0.07, 0.02), (0.07, 0.33), (0.062, 0.345), (0.045, 0.33)], '#fbeed3', round=0.006, steps=2, sides=28)
    # Wax that ran down.
    for way, long in ((0.6, 0.13), (1.3, 0.2), (2.9, 0.1), (4.4, 0.17), (5.4, 0.08)):
        x, z = math.cos(way) * 0.069, math.sin(way) * 0.069
        pipe([(x * 0.85, 0.343, z * 0.85), (x, 0.32, z), (x * 1.04, 0.33 - long, z * 1.04)], 0.012, '#fff6e2', around=2)
        ball(0.017, '#fff6e2', (x * 1.05, 0.33 - long, z * 1.05), sides=8)
    pipe([(0, 0.33, 0), (0.006, 0.385, 0)], 0.006, INK, around=1)
    lathe([(0.004, 0.36), (0.028, 0.4), (0.024, 0.435), (0.003, 0.5)], '#ffc15c', glow=1.0, sides=14, angle=180)
    light((0.14, 0.62, 0.16), '#ffb45c', 1.5)
    lathe([(0.003, 0.37), (0.014, 0.4), (0.002, 0.44)], '#fff3cf', (0, 0, 0.017), glow=1.0, sides=10, angle=180)


def glasses():
    for x in (-0.12, 0.12):
        pipe([(x + math.cos(k / 10 * math.tau) * 0.095, 0.095 + math.sin(k / 10 * math.tau) * 0.09, 0) for k in range(10)], 0.012, '#7d4529', 0.35, steps=3, around=2, ring=True)
        pipe([(x * 1.78, 0.12, 0), (x * 1.85, 0.115, -0.05), (x * 1.75, 0.07, -0.24), (x * 1.6, 0.015, -0.32)], 0.01, '#7d4529', 0.35, around=2)
    pipe([(-0.03, 0.115, 0), (0, 0.13, 0), (0.03, 0.115, 0)], 0.01, '#7d4529', 0.35, around=2)


def build():
    tile('#2f536f', '#28475f')
    # The blanket: patches sewn together, some with a pattern of their own.
    for i in range(5):
        for k in range(5):
            x, z = (i - 2) * 0.572, (k - 2) * 0.572
            colour = PATCHES[int('02531' '34102' '15430' '40253' '21304'[k * 5 + i])]
            box((0.566, 0.11, 0.566), colour, (x, 0.0, z), round=0.045, steps=4, rough=0.9)
            other = CREAM if colour != '#e9d9bd' else '#5a8f9c'
            kind = (i + k * 3) % 5
            PRINTING[0] = True
            if kind == 0:
                for dx in (-0.15, 0, 0.15):
                    for dz in (-0.15, 0, 0.15):
                        rod(0.026, 0.008, other, (x + dx, 0.056, z + dz), round=0, sides=12, rough=0.9)
            elif kind == 2:
                for d in (-0.15, -0.05, 0.05, 0.15):
                    chip((0.4, 0.008, 0.035), other, (x, 0.055, z + d), rough=0.9)
            elif kind == 3:
                for way in range(4):
                    ball(0.075, other, (x + math.cos(way * math.pi / 2) * 0.075, 0.052, z + math.sin(way * math.pi / 2) * 0.075), squash=0.14, sides=12)
                ball(0.045, GOLD, (x, 0.056, z), squash=0.3, sides=12)
            PRINTING[0] = False
            for side in (-1, 1):
                stitches((x - 0.22, 0.056, z + side * 0.235), (x + 0.22, 0.056, z + side * 0.235), '#fff6e2', 0.035, 0.03, 0.009)
                stitches((x + side * 0.235, 0.056, z - 0.22), (x + side * 0.235, 0.056, z + 0.22), '#fff6e2', 0.035, 0.03, 0.009)
    # Its hem, down the sides.
    for way in range(4):
        with place(turn=spin(y=way * math.pi / 2)):
            for k in range(14):
                box((0.19, 0.2, 0.05), PATCHES[(k * 5 + way) % 6], (-1.235 + k * 0.19, -0.13, 1.49), round=0.02, steps=2, rough=0.9)
            stitches((-1.28, -0.21, 1.518), (1.28, -0.21, 1.518), '#fff6e2', 0.05, 0.04, 0.01)

    with place((0.16, 0.045, 0.2), spin(y=0.5)):
        notebook()
    with place((0.98, 0.1, 0.94), spin(y=-0.75)):
        pen()
    # Books in the corner, and who sleeps on them.
    with place((-0.86, 0.05, -0.88), spin(y=0.35)):
        book((0, 0.09, 0), (0.98, 0.17, 0.76), '#b8432f', band=GOLD)
        book((0.02, 0.25, 0.01), (0.9, 0.14, 0.7), TEAL, spin(y=-0.12), band=CREAM)
        book((-0.02, 0.375, 0), (0.84, 0.11, 0.66), '#efbd58', spin(y=0.1), band='#8a5a2c')
        with place((-0.02, 0.43, 0.0), spin(y=0.1), 1.18):
            cat()
    with place((-1.12, 0.05, 0.28), size=1.15):
        candle()
    with place((-0.98, 0.05, 1.05), spin(y=0.3), 1.2):
        ink_bottle()
    with place((0.62, 0.055, -1.0), spin(y=0.6), 1.25):
        glasses()
    # Notes to stick on, a paper that wasn't good enough, and a few clips.
    with place((1.1, 0.06, -0.62), spin(y=0.35)):
        for k in range(4):
            chip((0.3, 0.014, 0.3), '#f6d873' if k % 2 == 0 else '#efcb5c', (0, 0.008 + k * 0.014, 0), spin(y=k * 0.03))
        sheet(lambda u, v: ((u - 0.5) * 0.3, 0.068 + 0.05 * max(0, v - 0.45) ** 1.4, (v - 0.5) * 0.3), 4, 8, '#fbe28a', thick=0.006)
        for k in range(3):
            chip((0.18 - k * 0.04, 0.004, 0.012), '#8a6a2c', (-0.02 - k * 0.02, 0.074, -0.08 + k * 0.05))
    crumpled = ball(0.115, '#fffaf0', (-0.42, 0.145, 1.18), sides=16)
    for point in crumpled.data.vertices:
        point.co *= 0.95 + 0.42 * noise.noise(point.co * 15 + Vector((4, 0, 0)))
    crumpled.data.polygons.foreach_set('use_smooth', [False] * len(crumpled.data.polygons))
    for x, z, way, colour in ((-0.08, 1.24, 0.4, RED), (0.14, 1.12, 1.5, GOLD), (1.24, 0.1, 2.0, MINT)):
        with place((x, 0.066, z), spin(y=way)):
            pipe([(-0.04, 0, 0.025), (0.06, 0, 0.025), (0.085, 0, 0), (0.06, 0, -0.025), (-0.06, 0, -0.025), (-0.08, 0, -0.005), (-0.06, 0, 0.012), (0.04, 0, 0.012)], 0.007, colour, 0.3, steps=3, around=1)
