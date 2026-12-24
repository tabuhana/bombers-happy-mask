# The clock: a small house with the real time on it, and a bird that lives there.

from shapes import *

FACE = -0.1


def leaves(points, colour, long=0.2):
    for (x, y), way in points:
        sheet(lambda u, v: (x + math.cos(way) * long * u - math.sin(way) * (v - 0.5) * long * 0.62 * math.sin(math.pi * min(1, u * 0.93 + 0.07)) ** 0.75,
                            y + math.sin(way) * long * u + math.cos(way) * (v - 0.5) * long * 0.62 * math.sin(math.pi * min(1, u * 0.93 + 0.07)) ** 0.75,
                            0.175 + 0.03 * math.sin(math.pi * u) - 0.05 * (2 * v - 1) ** 2), 9, 4, colour, thick=0.016)


def build():
    # The house, its boards, and its roof.
    walls = [(-0.58, -0.72), (0.58, -0.72), (0.58, 0.42), (0, 0.9), (-0.58, 0.42)]
    slab([(x, -y) for x, y in walls], 0.26, WOOD, (0, 0, -0.13), turn=FACING, round=0.02)
    with printed():
        for k in range(9):
            x = -0.5 + k * 0.125
            top = 0.42 + (0.48 * (1 - abs(x) / 0.58))
            chip((0.012, top + 0.66, 0.004), '#8d4f2c', (x, (top - 0.7) / 2, 0.131))
    for side in (-1, 1):
        with place((side * 0.33, 0.632, 0), spin(z=-side * math.atan2(0.48, 0.58))):
            box((0.98, 0.07, 0.44), '#7a3f28', (side * 0.05, 0.02, 0.03), round=0.022)
            for row in range(3):
                for k in range(8):
                    box((0.114, 0.026, 0.15), ('#b8553a', '#c46243', '#a94c34')[(k + row * 2) % 3], (side * 0.05 - 0.41 + k * 0.117, 0.066 + (2 - row) * 0.012, -0.1 + row * 0.125), round=0.01, steps=2, turn=spin(x=0.1))
    # The ridge, where they meet.
    rod(0.05, 0.47, '#7a3f28', (0, 0.955, 0.03), turn=FACING, sides=20, round=0.015)
    # The bird at its door, which stands open.
    rod(0.17, 0.02, '#3a2620', (0, 0.5, 0.128), turn=FACING, sides=36, round=0.004)
    pipe([(math.cos(k / 24 * math.tau) * 0.175, 0.5 + math.sin(k / 24 * math.tau) * 0.175, 0.138) for k in range(24)], 0.02, WOOD_LIGHT, steps=3, around=2, ring=True)
    with place((0.185, 0.5, 0.14), spin(y=0.55)):
        rod(0.155, 0.02, '#c98455', (0.155, 0, 0), turn=FACING, sides=32, round=0.005)
        ball(0.018, GOLD, (0.25, 0, 0.018), sides=10, rough=0.33)
    box((0.2, 0.025, 0.14), WOOD_LIGHT, (0, 0.365, 0.2), round=0.008, steps=2)
    with place((0, 0.378, 0.2)):
        blob([((0, 0.07, 0), 0.062, (1, 0.95, 1.15)), ((0, 0.14, 0.025), 0.05, (1, 1, 1))], '#f0c04a', fine=0.009, soft=4)
        for x in (-1, 1):
            ball(0.0085, INK, (x * 0.022, 0.152, 0.067), sides=8, rough=0.2)
            lathe([(0.003, -0.05), (0.022, -0.01), (0.026, 0.02), (0.003, 0.04)], '#dda52f', (x * 0.06, 0.075, -0.005), turn=Matrix.Diagonal((0.4, 1, 1, 1)) @ spin(x=1.9), sides=12, angle=180)
            pipe([(x * 0.02, 0.02, 0.01), (x * 0.02, 0.0, 0.015)], 0.005, '#d9803a', around=1)
        lathe([(0.015, 0), (0.002, 0.035)], '#e8772e', (0, 0.138, 0.072), turn=FACING, sides=8)
        for k in range(3):
            pipe([(0, 0.185, 0.02), (0, 0.21, 0.01 - k * 0.014)], 0.0045, '#dda52f', around=1, steps=2)
    # The dial.
    with place((0, FACE, 0.13)):
        lathe([(0.47, 0), (0.48, 0.04), (0.46, 0.075), (0.425, 0.075), (0.42, 0.02)], WOOD_DARK, turn=FACING, sides=80, round=0.012)
        lathe([(0.425, 0.0), (0.425, 0.045), (0.412, 0.058), (0.4, 0.04)], GOLD, turn=FACING, sides=80, rough=0.33, round=0.003, steps=1)
        rod(0.405, 0.03, '#fdf6e8', (0, 0, 0.033), turn=FACING, sides=72, round=0.003)
        with printed():
            for minute in range(60):
                way = minute / 60 * math.tau
                long, wide = (0.05, 0.014) if minute % 5 == 0 else (0.02, 0.006)
                chip((wide, long, 0.006), TEAL if minute % 5 else INK, (math.sin(way) * (0.385 - long / 2), math.cos(way) * (0.385 - long / 2), 0.048), spin(z=-way))
        for hour, words in ((12, 'XII'), (3, 'III'), (6, 'VI'), (9, 'IX')):
            way = hour / 12 * math.tau
            x, y = math.sin(way) * 0.275, math.cos(way) * 0.275
            wide = {'X': 0.05, 'V': 0.05, 'I': 0.024}
            left = x - sum(wide[one] for one in words) / 2
            for one in words:
                mid = left + wide[one] / 2
                strokes = {'I': [((0, 0.04), (0, -0.04))], 'X': [((-0.02, 0.04), (0.02, -0.04)), ((0.02, 0.04), (-0.02, -0.04))], 'V': [((-0.02, 0.04), (0, -0.04)), ((0.02, 0.04), (0, -0.04))]}
                for (a, b), (c, d) in strokes[one]:
                    pipe([(mid + a, y + b, 0.049), (mid + c, y + d, 0.049)], 0.006, INK, sharp=True, around=1, steps=1)
                left += wide[one]
        flower((0, 0.13, 0.05), 0.05, '#f0a49a', turn=FACING)
        # What the hands turn on.
        rod(0.013, 0.06, GOLD, (0, 0, 0.065), turn=FACING, round=0, sides=12, rough=0.33)
    # Leaves carved round it.
    leaves([((-0.56, -0.62), 0.9), ((-0.6, -0.42), 1.35), ((-0.36, -0.72), 0.35), ((0.56, -0.62), math.pi - 0.9), ((0.6, -0.42), math.pi - 1.35), ((0.36, -0.72), math.pi - 0.35)], '#6fae68', 0.22)
    # Two under the roof, along its slope.
    leaves([((-0.02, 0.765), math.pi + 0.68), ((0.02, 0.765), -0.68)], '#6fae68', 0.18)
    leaves([((-0.48, -0.7), 0.6), ((0.48, -0.7), math.pi - 0.6)], LEAF_DARK, 0.18)
    for x, y in ((-0.5, -0.63), (0.5, -0.63), (0, 0.765)):
        for k in range(3):
            ball(0.034, '#d8463a', (x + math.cos(k * 2.1) * 0.035, y + math.sin(k * 2.1) * 0.035, 0.21), sides=12, rough=0.35)
    box((1.24, 0.08, 0.32), WOOD_DARK, (0, -0.74, 0.02), round=0.025)
    # What drives it: two cones on chains, and what swings.
    for x, low in ((-0.24, -1.42), (0.26, -1.22)):
        many = int((-0.78 - low) / 0.032) + 2
        for k in range(many):
            with place((x, -0.79 - k * 0.032, 0.03), spin(y=(k % 2) * math.pi / 2)):
                pipe([(math.cos(j / 6 * math.tau) * 0.011, math.sin(j / 6 * math.tau) * 0.021, 0) for j in range(6)], 0.0045, GOLD, 0.33, steps=2, around=0, ring=True)
        with place((x, low - 0.16, 0.03)):
            lathe([(0.004, -0.12), (0.045, -0.08), (0.062, 0.0), (0.05, 0.08), (0.015, 0.13)], '#7a4a2c', sides=20, angle=180)
            for row in range(6):
                for k in range(8):
                    way = (k + row * 0.5) / 8 * math.tau
                    r = (0.03, 0.053, 0.062, 0.062, 0.054, 0.036)[row]
                    ball(0.019, '#94603a', (math.cos(way) * r, -0.09 + row * 0.036, math.sin(way) * r), squash=0.7, sides=6)
    pipe([(0.0, -0.72, 0.0), (0.05, -1.14, 0.0)], 0.011, WOOD_LIGHT, sharp=True, around=1)
    with place((0.055, -1.2, 0.0)):
        rod(0.095, 0.026, GOLD, turn=FACING, sides=32, round=0.008, rough=0.33)
        flower((0, 0, 0.016), 0.06, WOOD_LIGHT, turn=FACING, petals=6)


def hand(name, long, wide, z):
    points = [(-wide * 0.3, -0.05), (wide * 0.3, -0.05), (wide * 0.3, long * 0.5), (wide * 0.95, long * 0.66), (0, long), (-wide * 0.95, long * 0.66), (-wide * 0.3, long * 0.5)]
    many = len(points)
    both = [(x, y, -0.006) for x, y in points] + [(x, y, 0.006) for x, y in points]
    faces = [tuple(reversed(range(many))), tuple(range(many, many * 2))] + [(k, (k + 1) % many, (k + 1) % many + many, k + many) for k in range(many)]
    shape(name, both, faces, INK, round=0.003, steps=1)
    if name == 'minute-hand':
        rod(0.032, 0.03, RED, (0, 0, 0.008), turn=FACING, round=0.008, sides=20)


LIVE = [('hour-hand', (0, FACE, 0.194), lambda: hand('hour-hand', 0.21, 0.042, 0)), ('minute-hand', (0, FACE, 0.212), lambda: hand('minute-hand', 0.32, 0.03, 0))]
