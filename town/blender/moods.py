# Moods: jars on two shelves, each filled with the marbles of one mood, as in the app.

from shapes import *

# Its colour, how full it is, and how its label looks: 1 glad, 0 so-so, -1 not.
TOP = [('#f6c445', 0.92, 1), ('#ec6a9c', 0.66, 1), ('#4ca9a0', 0.5, 1)]
LOW = [('#5c79c7', 0.42, -1), ('#ff8a3d', 0.78, 1)]
JAR, TALL = 0.19, 0.44
UPPER, LOWER = 0.02, -0.68


def board(y, w):
    for z, colour in ((-0.1, '#a05c36'), (0.055, WOOD), (0.21, '#b0683f')):
        box((w, 0.07, 0.15), colour, (0, y - 0.035, z), round=0.014, steps=2)
    for x in (-1, 1):
        with place((x * w * 0.36, y - 0.07, 0)):
            pipe([(0, 0, 0.2), (0, -0.05, 0.12), (0, -0.16, 0.02), (0, -0.22, -0.13)], 0.017, INK, 0.5, around=2)
            box((0.05, 0.27, 0.025), INK, (0, -0.12, -0.15), round=0.01, steps=2)
            ball(0.017, GOLD, (0, -0.21, -0.13), sides=10, rough=0.3)


def full_jar(at, colour, share, mood, way):
    with place(at, spin(y=way)):
        # Marbles, ring on ring, the outer ones against the glass.
        r = 0.048
        rows = max(1, round(share * 0.36 / (r * 1.62)))
        for row in range(rows):
            y = 0.03 + r + row * r * 1.62
            for ring, many in ((JAR - 0.028 - r, 9), (JAR - 0.03 - r * 2.9, 4)):
                if ring < 0.05 and row < rows - 1:
                    continue
                for k in range(many):
                    if row == rows - 1 and random.random() < 0.3:
                        continue
                    turn = (k + row * 0.5) / many * math.tau
                    ball(r * random.uniform(0.92, 1.03), mix(colour, random.choice(['#ffffff', '#ffffff', '#40304a']), random.choice([0, 0, 0.16, 0.26])), (math.cos(turn) * ring, y + random.uniform(-0.007, 0.007), math.sin(turn) * ring), sides=14, rough=0.25)
        # The cork, a bit of cloth over it and string round that.
        rod(0.125, 0.09, '#c99b67', (0, TALL + 0.055, 0), sides=28, round=0.014)
        for k in range(12):
            chip((0.012, 0.012, 0.012), '#9a6c3c', (math.cos(k * 2.4) * 0.028 * math.sqrt(k), TALL + 0.097, math.sin(k * 2.4) * 0.028 * math.sqrt(k)))
        pipe([(math.cos(k / 14 * math.tau) * 0.128, TALL + 0.005, math.sin(k / 14 * math.tau) * 0.128) for k in range(14)], 0.012, '#b98d56', 0.9, steps=2, around=1, ring=True)
        pipe([(0.02, TALL + 0.005, 0.13), (0.055, TALL - 0.05, 0.165), (0.05, TALL - 0.1, 0.19)], 0.007, '#b98d56', 0.9, around=1)
        # Its label, with a face.
        with place((0, 0.17, 0)):
            sheet(lambda u, v: (math.sin((u - 0.5) * 1.05) * (JAR + 0.004), (v - 0.5) * 0.17, math.cos((u - 0.5) * 1.05) * (JAR + 0.004)), 10, 1, PAPER, thick=0.006)
            out = JAR + 0.011
            for x in (-0.034, 0.034):
                ball(0.0125, INK, (x, 0.022, out * 0.985), sides=10)
            pipe([(x, -0.022 + mood * (x * x * 21 - 0.014), out * (1 - x * x * 11)) for x in (-0.036, -0.02, 0, 0.02, 0.036)], 0.0065, INK, steps=3, around=1)
            for x in (-0.062, 0.062):
                rod(0.011, 0.004, PINK, (x, -0.006, out * 0.955), turn=FACING, round=0, sides=10)


JARS = [(x, UPPER, 0.05, *one, way) for x, one, way in zip((-0.52, -0.05, 0.42), TOP, (0.12, -0.08, 0.1))] + [(x, LOWER, 0.05, *one, way) for x, one, way in zip((-0.14, 0.36), LOW, (0.15, -0.1))]


def glass():
    for x, y, z, _, _, _, way in JARS:
        with place((x, y, z), spin(y=way)):
            lathe([(JAR * 0.88, 0.0), (JAR * 0.97, 0.008), (JAR, 0.03), (JAR, 0.32), (JAR * 0.97, 0.36), (JAR * 0.86, 0.39), (0.135, 0.405), (0.128, 0.42), (0.128, TALL + 0.015)], '#d9f0ee', sides=64, angle=180, rough=0.08, clear=0.26)
            # Where the light runs down it.
            for turn, wide, low, high in ((-0.95, 0.17, 0.06, 0.33), (-0.66, 0.06, 0.12, 0.33)):
                sheet(lambda u, v: (math.sin(turn + (u - 0.5) * wide) * (JAR + 0.003), low + (high - low) * v, math.cos(turn + (u - 0.5) * wide) * (JAR + 0.003)), 4, 1, '#ffffff', clear=0.6, rough=0.2)


# Small, round and not sure about any of it.
def owl():
    body, light = '#9a7258', '#f3e2c8'
    blob([((0, 0.13, 0), 0.13, (0.95, 1.02, 0.85)), ((0, 0.24, 0.005), 0.112, (1.05, 0.85, 0.9))], body, fine=0.014, soft=6)
    blob([((0, 0.105, 0.052), 0.092, (0.85, 1.05, 0.75))], light, fine=0.013, soft=3)
    for row in range(3):
        for k in range(3 - row % 2):
            middle, y = (k - (2 - row % 2) / 2) * 0.05, 0.145 - row * 0.034
            # On its breast, which is round.
            pipe([(x, high, 0.049 + 0.069 * math.sqrt(max(0, 1 - (x / 0.0782) ** 2 - ((high - 0.105) / 0.0966) ** 2))) for x, high in ((middle - 0.013, y), (middle, y - 0.011), (middle + 0.013, y))], 0.0055, '#b98d68', steps=2, around=0)
    for x in (-1, 1):
        rod(0.049, 0.016, light, (x * 0.047, 0.255, 0.09), turn=spin(x=math.pi / 2, y=x * 0.22), sides=22, round=0.006)
        ball(0.026, INK, (x * 0.047, 0.255, 0.098), sides=14, rough=0.2)
        ball(0.008, '#ffffff', (x * 0.047 + 0.01, 0.266, 0.121), sides=8)
        lathe([(0.03, 0), (0.003, 0.07)], body, (x * 0.075, 0.31, 0), turn=spin(z=-x * 0.4), sides=10)
        with place((x * 0.118, 0.14, 0.0), spin(z=x * 0.12)):
            lathe([(0.004, -0.13), (0.035, -0.08), (0.062, 0.0), (0.055, 0.05), (0.004, 0.09)], '#7c5843', turn=Matrix.Diagonal((0.4, 1, 1, 1)), sides=18, angle=180)
        for toe in (-1, 0, 1):
            ball(0.013, '#e09a3c', (x * 0.045 + toe * 0.017, 0.008, 0.1), sides=8)
    lathe([(0.017, 0), (0.002, 0.035)], '#e09a3c', (0, 0.235, 0.1), turn=spin(x=2.2), sides=10)


def build():
    bulbs([(-0.82, UPPER - 0.073, 0.27), (0.0, UPPER - 0.073, 0.27), (0.82, UPPER - 0.073, 0.27)], ['#ffd98a'], sag=0.05, each=0.12, r=0.016)
    light((0, UPPER - 0.2, 0.55), '#ffcf8a', 0.7)
    board(UPPER, 1.66)
    board(LOWER, 1.66)
    # Two irons that hold both.
    for x in (-1, 1):
        box((0.05, 1.16, 0.025), INK, (x * 1.66 * 0.36, -0.45, -0.165), round=0.01, steps=2)
    for x, y, z, colour, share, mood, way in JARS:
        full_jar((x, y, z), colour, share, mood, way)
    # A plant that hangs down at the side.
    with place((0.7, LOWER, 0.03)):
        lathe([(0.075, 0), (0.105, 0.05), (0.11, 0.13), (0.1, 0.13), (0.095, 0.11)], CREAM, sides=28, round=0.006, rough=0.4)
        for k in range(10):
            way = k / 10 * math.tau
            chip((0.02, 0.02, 0.008), RED, (math.cos(way) * 0.108, 0.085, math.sin(way) * 0.108), spin(y=math.pi / 2 - way) @ spin(z=0.785))
        for k, (x, z, long) in enumerate(((0.12, 0.1, 0.5), (0.02, 0.15, 0.36), (0.17, 0.0, 0.62), (-0.08, 0.12, 0.2))):
            path = [(0, 0.12, 0), (x * 0.7, 0.18, z * 0.7), (x, 0.08, z * 1.3), (x * 1.05, 0.08 - long * 0.5, z * 1.45), (x * 0.95, 0.08 - long, z * 1.35)]
            pipe(path, 0.0075, LEAF_DARK, around=1)
            many = int(long / 0.055) + 3
            for j in range(many):
                t = (j + 0.6) / many * 4
                a, b = Vector(path[int(min(3, t))]), Vector(path[int(min(3, t)) + 1])
                leaf(tuple(a.lerp(b, t - int(min(3, t)))), j * 2.6 + k, 0.09, 0.075, 0.35, random.choice([LEAF, '#8cc583', LEAF_DARK]), rows=5, thick=0.007)
        for k in range(9):
            leaf((0, 0.11, 0), k * 2.4, 0.15, 0.085, 0.8, random.choice([LEAF, '#8cc583']), rows=4, thick=0.007)
    with place((-0.6, LOWER, 0.08), spin(y=0.2), 1.2):
        owl()
    # A star that leans on the wall.
    star = [(math.sin(k / 10 * math.tau) * (0.1 if k % 2 == 0 else 0.048), math.cos(k / 10 * math.tau) * (0.1 if k % 2 == 0 else 0.048)) for k in range(10)]
    slab(star, 0.045, GOLD, (0.72, UPPER + 0.085, 0.0), turn=spin(x=math.pi / 2 - 0.2), round=0.014, rough=0.35)
