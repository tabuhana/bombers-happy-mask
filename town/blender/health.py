# Health: a picnic on the grass, and three pots in which your habits grow.

from shapes import *

GREENS = ['#79ad56', '#81b35b', '#73a653', '#89ba61']


def ground(x, z):
    return 0.02 + rough_ground(x, z, 1.4, 0.05)


def cloth():
    # Red, white, and the two over one another.
    colours = {0: '#fdf3e2', 1: '#ec9a86', 2: '#cf4a38'}

    def fall(u, v):
        x, z = (u - 0.5) * 2.0, (v - 0.5) * 1.75
        side = max(0, abs(u - 0.5) * 2 - 0.9) + max(0, abs(v - 0.5) * 2 - 0.9)
        return (x, 0.055 + 0.018 * math.sin(x * 5 + 1) * math.sin(z * 4) - side * 0.22 + 0.012 * math.sin((x + z) * 16) * min(1, side * 9), z)

    sheet(fall, 40, 35, lambda i, k: colours[(i // 2 % 2) + (k // 2 % 2)], thick=0.014, rough=0.9)
    for k in range(40):
        for v in (0, 1):
            x, y, z = fall((k + 0.5) / 40, v)
            chip((0.018, 0.012, 0.07), '#fdf3e2', (x, y - 0.004, z + (0.035 if v else -0.035)))
    for k in range(35):
        for u in (0, 1):
            x, y, z = fall(u, (k + 0.5) / 35)
            chip((0.07, 0.012, 0.018), '#fdf3e2', (x + (0.035 if u else -0.035), y - 0.004, z))


def apple(at, colour=RED, turn=None, size=1.0):
    with place(at, turn, size):
        lathe([(0.012, 0.028), (0.05, 0.004), (0.098, 0.05), (0.112, 0.115), (0.085, 0.175), (0.045, 0.186), (0.012, 0.165)], colour, sides=24, angle=180, rough=0.35)
        pipe([(0, 0.165, 0), (0.008, 0.2, 0), (0.025, 0.232, 0)], 0.007, WOOD_DARK, around=1)
        leaf((0.012, 0.205, 0), 0.6, 0.1, 0.05, 0.5, LEAF, rows=4, thick=0.008)


def basket():
    # Woven: over one stake and under the next.
    round_ = 72
    def weave(u, v):
        way, row = u * math.tau, v * 9
        out = 0.36 + 0.1 * v + 0.017 * math.cos(way * 18) * math.cos(row * math.pi)
        return (math.cos(way) * out * 1.12, 0.02 + v * 0.36, math.sin(way) * out * 0.86)
    sheet(weave, round_ * 2, 18, lambda i, k: '#c98d4a' if k // 2 % 2 else STRAW, thick=0.02)
    slab([(math.cos(-k / 30 * math.tau) * 0.4, math.sin(-k / 30 * math.tau) * 0.31) for k in range(30)], 0.03, '#a86f36', round=0.005)
    for turn in (0, 1):
        pipe([(math.cos(k / 36 * math.tau) * 0.52, 0.385 + 0.013 * math.cos(k * math.pi + turn * math.pi), math.sin(k / 36 * math.tau) * 0.402) for k in range(36)], 0.022, '#b67a3c' if turn else STRAW, steps=3, around=2, ring=True)
    for shift in (-0.022, 0.022):
        pipe([(-0.51, 0.34, shift), (-0.44, 0.7, shift * 0.5), (0, 0.86, -shift), (0.44, 0.7, shift * 0.5), (0.51, 0.34, shift)], 0.021, '#b67a3c' if shift > 0 else STRAW, around=3)
    # What is in it: a cloth, bread, a bottle and apples.
    sheet(lambda u, v: ((u - 0.5) * 0.9 * math.sqrt(max(0.02, 1 - ((v - 0.5) * 1.7) ** 2)), 0.34 + 0.05 * math.sin(u * 9 + v * 4) * math.sin(v * 7), (v - 0.5) * 0.68), 18, 14, lambda i, k: '#bfd9d3' if (i // 2 + k // 2) % 2 else '#f7ecd6', thick=0.012)
    with place((-0.14, 0.52, -0.1), spin(y=0.5, z=1.05)):
        blob([((0, -0.3 + k * 0.1, 0), 0.085 - abs(k - 3) * 0.006, (1, 1, 1)) for k in range(7)], '#d8944a', soft=5)
        # Cut on top, where it is seen.
        seen = (spin(y=0.5, z=1.05).inverted() @ Vector((0.5, 0.8, 0.6))).normalized()
        up = math.atan2(seen.z, seen.x)
        for k in range(5):
            pipe([(math.cos(up + a) * 0.083, -0.23 + k * 0.105 + a * 0.05, math.sin(up + a) * 0.083) for a in (-0.7, -0.25, 0.25, 0.7)], 0.012, '#f6d9a0', around=1)
    with place((0.2, 0.36, -0.12), spin(z=-0.28)):
        lathe([(0.085, 0), (0.09, 0.02), (0.09, 0.22), (0.036, 0.32), (0.034, 0.4)], '#f3a64b', rough=0.2, sides=24, round=0.008)
        rod(0.042, 0.06, CREAM, (0, 0.42, 0), sides=20)
        rod(0.093, 0.11, PAPER, (0, 0.13, 0), sides=24, round=0.002)
        ball(0.036, '#f3a64b', (0, 0.13, 0.086), squash=1, sides=12)
    apple((0.02, 0.3, 0.16), RED, spin(z=0.2))
    apple((0.24, 0.33, 0.12), '#9cbf4f', spin(x=0.3))


def plate(r, colour, at, rim=None):
    with place(at):
        lathe([(r * 0.55, 0), (r * 0.7, 0.012), (r, 0.045), (r * 0.985, 0.055), (r * 0.7, 0.026), (0.004, 0.022)], colour, rough=0.3, sides=56, angle=180)
        if rim:
            pipe([(math.cos(k / 24 * math.tau) * r * 0.985, 0.052, math.sin(k / 24 * math.tau) * r * 0.985) for k in range(24)], 0.0075, rim, 0.3, steps=3, around=1, ring=True)


def toast(at, turn):
    outline = [(-0.13, 0.13), (-0.13, -0.06), (-0.155, -0.1), (-0.13, -0.15), (-0.06, -0.165), (0, -0.155), (0.06, -0.165), (0.13, -0.15), (0.155, -0.1), (0.13, -0.06), (0.13, 0.13)][::-1]
    with place(at, turn):
        slab(outline, 0.05, '#c98342', round=0.014)
        slab([(x * 0.88, z * 0.88) for x, z in outline], 0.055, '#f4d9a4', round=0.004)
        # A fried egg.
        slab([(math.cos(-k / 22 * math.tau) * (0.1 + 0.014 * math.sin(k * 1.9)), math.sin(-k / 22 * math.tau) * (0.1 + 0.014 * math.cos(k * 1.3))) for k in range(22)], 0.018, '#fffdf6', (0.005, 0.054, -0.01), round=0.008)
        ball(0.042, '#f7b733', (0.01, 0.073, -0.005), squash=0.55, sides=18, rough=0.3)


def tea():
    # The pot, with a sprig painted on it.
    with place((0.56, 0.06, -0.3), spin(y=0.35), 1.1):
        lathe([(0.12, 0), (0.13, 0.015), (0.19, 0.07), (0.215, 0.15), (0.19, 0.24), (0.12, 0.29), (0.11, 0.3)], '#f3e7d0', rough=0.28, sides=48, angle=180)
        lathe([(0.12, 0.292), (0.115, 0.31), (0.06, 0.345), (0.012, 0.35)], TEAL, rough=0.28, sides=36, angle=180)
        ball(0.028, GOLD, (0, 0.372, 0), sides=14, rough=0.3)
        # The spout, wide where it grows out of the pot.
        at = [Vector(p) for p in ((0.15, 0.09, 0), (0.27, 0.1, 0), (0.285, 0.225, 0), (0.36, 0.285, 0))]
        spout = []
        for k in range(13):
            t = k / 12
            spot = at[0] * (1 - t) ** 3 + at[1] * 3 * t * (1 - t) ** 2 + at[2] * 3 * t * t * (1 - t) + at[3] * t ** 3
            spout.append((tuple(spot), 0.066 - 0.036 * t ** 0.7, (1, 1, 1)))
        blob(spout, '#f3e7d0', rough=0.28, fine=0.011, soft=4)
        pipe([(-0.17, 0.23, 0), (-0.29, 0.25, 0), (-0.31, 0.14, 0), (-0.19, 0.09, 0)], 0.02, TEAL, 0.28, around=3)
        for level in (0.085, 0.222):
            r = 0.198 if level < 0.1 else 0.2
            pipe([(math.cos(k / 20 * math.tau) * r, level, math.sin(k / 20 * math.tau) * r) for k in range(20)], 0.006, TEAL, 0.28, steps=2, around=1, ring=True)
        for k in range(8):
            way = math.pi / 2 + (k - 3.5) * 0.17
            ball(0.024, '#e0745c' if k % 2 else LEAF_DARK, (math.cos(way) * 0.211, 0.152 + 0.018 * math.sin(k * 2.2), math.sin(way) * 0.211), sides=10, rough=0.4)
    # A cup of it, a biscuit beside it.
    plate(0.17, '#f3e7d0', (0.72, 0.046, 0.3), TEAL)
    with place((0.72, 0.066, 0.3), spin(y=0.7)):
        lathe([(0.05, 0), (0.055, 0.012), (0.1, 0.06), (0.112, 0.13), (0.104, 0.13), (0.09, 0.07), (0.003, 0.06)], TEAL, rough=0.28, sides=36, angle=180)
        rod(0.1, 0.006, '#b5672a', (0, 0.112, 0), round=0, rough=0.15, sides=28)
        pipe([(0.105, 0.11, 0), (0.165, 0.105, 0), (0.15, 0.05, 0), (0.09, 0.045, 0)], 0.012, TEAL, 0.28, around=2)


def berries():
    lathe([(0.07, 0), (0.08, 0.02), (0.17, 0.08), (0.2, 0.15), (0.19, 0.15), (0.15, 0.09), (0.003, 0.05)], '#5a8fb0', (-0.62, 0.055, 0.52), rough=0.3, sides=40, angle=180)
    for k in range(12):
        far = 0.045 * math.sqrt(k)
        with place((-0.62 + math.cos(k * 2.4) * far, 0.2 - k * 0.004, 0.52 + math.sin(k * 2.4) * far), spin(x=random.uniform(-0.7, 0.7), z=random.uniform(-0.7, 0.7))):
            lathe([(0.004, -0.055), (0.03, -0.03), (0.048, 0.015), (0.036, 0.04), (0.004, 0.044)], '#d83f3a', sides=14, angle=180, rough=0.35)
            for seed in range(6):
                way = seed / 6 * math.tau
                chip((0.006, 0.009, 0.006), '#ffe08a', (math.cos(way) * 0.045, -0.002 + 0.012 * (seed % 2), math.sin(way) * 0.045))
            for green in range(5):
                leaf((0, 0.04, 0), green / 5 * math.tau, 0.045, 0.02, 0.3, LEAF_DARK, rows=2, thick=0.004)


# How far each habit has grown.
def habits():
    for x in (-0.58, 0.58):
        for z in (-0.1, 0.1):
            box((0.06, 0.24, 0.06), WOOD_DARK, (x, 0.12, z), round=0.012, steps=2, turn=spin(z=math.copysign(0.09, x)))
    for z in (-0.095, 0.0, 0.095):
        box((1.42, 0.05, 0.086), WOOD if z else '#b46c42', (0, 0.262, z), round=0.012, steps=2)
    top = 0.287
    for x, colour, size in ((-0.47, '#e9d9bd', 0.8), (0.0, RED, 0.86), (0.47, TEAL, 0.92)):
        pot(colour, size, (x, top, 0))
        # Done today.
        with place((x, top + 0.15 * size, 0), spin(y=0.6)):
            rod(0.058, 0.012, PAPER, (0, 0, 0.163 * size), turn=FACING, round=0, sides=20)
            pipe([(-0.026, 0.002, 0.163 * size + 0.008), (-0.006, -0.022, 0.163 * size + 0.008), (0.03, 0.026, 0.163 * size + 0.008)], 0.0075, LEAF_DARK, around=1, sharp=True)
    # A sprout.
    pipe([(-0.47, top + 0.2, 0), (-0.46, top + 0.28, 0), (-0.47, top + 0.33, 0)], 0.012, LEAF, around=2)
    for way in (0.6, 0.6 + math.pi):
        leaf((-0.47, top + 0.325, 0), way, 0.12, 0.075, 0.7, '#9ad07a', rows=5, thick=0.01)
    # One half grown.
    pipe([(0, top + 0.2, 0), (0.015, top + 0.42, 0), (0, top + 0.6, 0.01)], 0.014, LEAF_DARK, around=2)
    for k in range(9):
        leaf((0.008, top + 0.27 + k * 0.04, 0), k * 2.4, 0.2 - k * 0.011, 0.085, 0.5 + k * 0.06, LEAF if k % 2 else '#85c077', rows=5, thick=0.01)
    # And one in bloom.
    for k in range(5):
        way, far = k * 1.257 + 0.3, 0.11 if k else 0.0
        tip = Vector((0.47 + math.cos(way) * far, top + 0.6 + (0.16 if k == 0 else 0.03 * (k % 3)), math.sin(way) * far))
        pipe([(0.47, top + 0.22, 0), (0.47 + math.cos(way) * far * 0.3, top + 0.42, math.sin(way) * far * 0.3), tuple(tip)], 0.012, LEAF_DARK, around=2)
        flower(tuple(tip), 0.115, ('#f6a7b5', '#fff3e4', '#f0776f', '#f6a7b5', '#fff3e4')[k], turn=spin(x=0.5 + 0.35 * math.sin(way), z=-0.45 * math.cos(way) - 0.25), petals=7)
    for k in range(10):
        leaf((0.47, top + 0.25 + k * 0.018, 0), k * 2.4 + 0.5, 0.24, 0.1, 0.45 + (k % 3) * 0.2, LEAF if k % 3 else LEAF_DARK, rows=5, thick=0.01)


def bird():
    body, light = '#6fb0cf', '#fbeeda'
    blob([((0, 0.13, 0), 0.105, (1, 0.95, 1.1)), ((0, 0.235, 0.05), 0.08, (1, 1, 1)), ((0, 0.12, -0.09), 0.055, (0.9, 0.7, 1.5))], body, fine=0.012, soft=5)
    blob([((0, 0.115, 0.045), 0.085, (0.92, 0.95, 1)), ((0, 0.2, 0.09), 0.045, (1, 1, 0.8))], light, fine=0.012, soft=4)
    box((0.055, 0.016, 0.15), '#4b86a8', (0, 0.085, -0.19), round=0.007, turn=spin(x=-0.12), steps=2)
    for x in (-1, 1):
        with place((x * 0.098, 0.135, -0.02), spin(z=x * 0.12)):
            lathe([(0.004, -0.125), (0.034, -0.07), (0.054, 0.0), (0.046, 0.045), (0.004, 0.072)], '#4b86a8', turn=Matrix.Diagonal((0.32, 1, 1, 1)) @ spin(x=math.pi / 2 + 0.35), sides=16, angle=180)
        ball(0.0125, INK, (x * 0.05, 0.255, 0.105), sides=10, rough=0.2)
        pipe([(x * 0.035, 0.05, 0.01), (x * 0.037, 0.0, 0.015), (x * 0.037, -0.004, 0.055)], 0.007, '#d98a3a', around=1)
    lathe([(0.02, 0), (0.003, 0.05)], '#f0a23c', (0, 0.235, 0.125), turn=FACING, sides=10)


def butterfly(at, turn, colour):
    with place(at, turn):
        pipe([(0, 0, -0.045), (0, 0.006, 0), (0, 0, 0.05)], 0.009, INK, around=2)
        for x in (-1, 1):
            with place(turn=spin(z=x * 0.75)):
                ball(0.055, colour, (x * 0.055, 0, 0.022), squash=0.08, sides=14)
                ball(0.04, mix(colour, '#ffffff', 0.35), (x * 0.045, 0, -0.035), squash=0.1, sides=12)


def fence():
    for k in range(8):
        z = -1.22 + k * 0.21
        tall = 0.46 + 0.02 * math.sin(k * 2.3)
        slab([(-0.055, 0), (0.055, 0), (0.055, -tall), (0, -tall - 0.07), (-0.055, -tall)][::-1], 0.035, '#fbf2df', (-1.36, ground(-1.36, z) - 0.03, z), turn=spin(y=math.pi / 2) @ spin(x=math.pi / 2) @ Matrix.Rotation(0.03 * math.sin(k * 5), 4, 'Y'), round=0.008)
    for y in (0.16, 0.36):
        box((0.03, 0.06, 1.72), '#eadfc6', (-1.37, y, -0.48), round=0.01, steps=2)
    bulbs([(-1.33, 0.5, -1.2), (-1.33, 0.5, -0.62), (-1.33, 0.5, 0.24)], ['#ffd98a', '#ffb0a0', '#bfe8d8'])
    light((-0.85, 0.8, -0.4), '#ffd08a', 1.25)


def build():
    # Earth with stones in it, and grass that hangs over its side.
    box((3, 0.52, 3), '#8a5a3c', (0, -0.33, 0), round=0.2, steps=6)
    for way in range(4):
        with place(turn=spin(y=way * math.pi / 2)):
            for k in range(6):
                ball(random.uniform(0.045, 0.1), random.choice(['#b79a7c', '#a3866c', '#6e4630', '#c9ae8e']), (random.uniform(-1.2, 1.2), random.uniform(-0.46, -0.26), 1.475), squash=0.7, sides=12)
            edge = [(-1.45 + k * 0.0725, -0.13 - 0.055 * math.sin(k * 1.7) - 0.05 * math.sin(k * 0.61 + way)) for k in range(41)]
            points = [(x, 0.0, 1.5) for x, _ in edge] + [(x, y, 1.525) for x, y in edge]
            shape('hang', points, [(k, k + 41, k + 42, k + 1) for k in range(40)], '#76a957', angle=180, rough=0.95).modifiers.new('thick', 'SOLIDIFY').thickness = 0.05
    box((3.0, 0.14, 3.0), '#76a957', (0, -0.07, 0), round=0.065, steps=4, rough=0.95)
    patches = {}
    def green(i, k):
        x, z = i / 44 * 2.9 - 1.45, k / 44 * 2.9 - 1.45
        return GREENS[min(3, max(0, int((noise.noise(Vector((x * 1.9, 0.4, z * 1.9))) * 0.9 + 0.5) * 4)))]
    def top(u, v):
        x, z = (u - 0.5) * 2.88, (v - 0.5) * 2.88
        near = min(1, (1 - max(abs(u - 0.5), abs(v - 0.5)) * 2) * 9)
        return (x, 0.004 + (ground(x, z) - 0.004) * near, z)
    sheet(top, 44, 44, green, rough=0.95)

    with place((0.14, 0, 0.18), spin(y=0.22)):
        cloth()
        with place((-0.42, 0.055, -0.36), spin(y=0.5), 0.92):
            basket()
        plate(0.33, '#fbf4e6', (0.08, 0.06, 0.42), '#d9765f')
        toast((0.0, 0.09, 0.38), spin(y=0.6))
        toast((0.17, 0.1, 0.5), spin(y=-0.35, z=0.12))
        for k in range(3):
            leaf((-0.12, 0.1, 0.56), 1.9 + k * 0.5, 0.16, 0.08, 0.35, '#8cc56a', rows=4, thick=0.008)
        tea()
        berries()
        apple((-0.1, 0.06, -0.02 + 0.02), '#d8463a', spin(z=0.15), 0.9)
    with place((0.35, 0.02, -1.16)):
        habits()
    fence()
    with place((-0.92, 0.03, 0.98), spin(y=0.9), 1.25):
        bird()
    with place((-1.1, 0.72, 0.52), spin(y=-0.9, x=-0.5), 1.5):
        butterfly((0, 0, 0), None, '#c99ae0')
    # Grass and flowers wherever nothing stands.
    grown = 0
    while grown < 95:
        x, z = random.uniform(-1.38, 1.38), random.uniform(-1.38, 1.38)
        on_cloth = Matrix.Rotation(-0.22, 4, 'Y') @ Vector((x - 0.14, 0, z - 0.18))
        if abs(on_cloth.x) < 1.06 and abs(on_cloth.z) < 0.95 or (abs(z + 1.16) < 0.14 and -0.45 < x < 1.1):
            continue
        grown += 1
        if grown % 6 == 0:
            tall = random.uniform(0.1, 0.17)
            pipe([(x, ground(x, z) - 0.02, z), (x + 0.01, ground(x, z) + tall, z)], 0.007, LEAF_DARK, steps=1, around=1)
            flower((x + 0.01, ground(x, z) + tall, z), 0.055, random.choice(['#fff6e6', '#f6c9d0', '#fbe08a', '#c8b4ec']), petals=5, turn=spin(x=random.uniform(0, 0.5)))
        else:
            tuft((x, ground(x, z) - 0.02, z), random.uniform(0.09, 0.19), ['#6b9f4c', '#83b85c', '#9acb70'])
    for x, z, r in ((-0.98, -0.9, 0.13), (-0.8, -1.08, 0.09), (1.28, 1.24, 0.1)):
        stone = ball(r, '#b9b2a6', (x, 0.04, z), squash=0.62, sides=14, rough=0.95)
        for point in stone.data.vertices:
            point.co *= 1 + 0.35 * noise.noise(point.co * 9 + Vector((x, 0, z)))
