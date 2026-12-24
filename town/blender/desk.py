# The Terminal: a desk with an old computer on it, and a rubber duck that listens.

from shapes import *

SHELL, SHELL_DARK, SCREEN = '#eadcc2', '#cdbb9b', '#12333a'


def computer():
    box((0.82, 0.62, 0.5), SHELL, (0, 0.47, -0.08), round=0.07, steps=5)
    box((0.6, 0.46, 0.26), SHELL_DARK, (0, 0.47, -0.42), round=0.08, steps=4)
    for k in range(6):
        chip((0.4, 0.014, 0.02), '#9c8c70', (0, 0.36 + k * 0.045, -0.546))
    box((0.7, 0.5, 0.05), SHELL_DARK, (0, 0.49, 0.165), round=0.024, steps=4)
    box((0.62, 0.42, 0.05), SCREEN, (0, 0.495, 0.175), round=0.024, steps=5, rough=0.2)
    # A prompt, what came of it, and the next one.
    with printed():
        for row, words in enumerate(([('#f0c25e', 0.05), ('#bfe0d6', 0.2)], [('#7fc9a8', 0.13), ('#7fc9a8', 0.09), ('#e58f7a', 0.12)], [('#7fc9a8', 0.09), ('#8ab6d8', 0.16)], [('#7fc9a8', 0.17), ('#8ab6d8', 0.07)], [('#f0c25e', 0.05), ('#bfe0d6', 0.1)])):
            x = -0.26
            for colour, long in words:
                chip((long, 0.022, 0.006), colour, (x + long / 2, 0.645 - row * 0.062, 0.203), glow=0.7)
                x += long + 0.022
        chip((0.026, 0.036, 0.006), '#f7ecd6', (-0.07, 0.397, 0.203), glow=0.8)
    # Its foot, with the slot, the lamp that says it is on, and a sticker.
    box((0.94, 0.15, 0.62), SHELL, (0, 0.085, -0.06), round=0.035, steps=4)
    chip((0.26, 0.018, 0.01), '#5b5048', (0.22, 0.1, 0.251))
    chip((0.05, 0.03, 0.012), '#bca985', (0.22, 0.075, 0.251))
    ball(0.013, '#7ff0b0', (-0.38, 0.085, 0.25), sides=10, glow=1.0)
    for k in range(5):
        chip((0.1, 0.006, 0.008), '#b3a283', (-0.2, 0.06 + k * 0.016, 0.251))
    with place((0.34, 0.7, 0.176)):
        flower((0, 0, 0), 0.04, '#f0a49a', turn=FACING)
    # Its lead goes down behind, over the floor and into the socket at the back of the drawers.
    pipe([(0.2, 0.08, -0.36), (0.3, 0.03, -0.45), (0.42, -0.1, -0.47), (0.46, -0.6, -0.45), (0.52, -1.0, -0.45), (0.74, -1.015, -0.42), (0.9, -0.93, -0.41), (0.9, -0.86, -0.38)], 0.014, INK)
    box((0.12, 0.14, 0.03), SHELL, (0.9, -0.84, -0.325), round=0.012, steps=2)
    box((0.05, 0.05, 0.06), INK, (0.9, -0.85, -0.36), round=0.01, steps=2)


def keyboard():
    box((0.8, 0.045, 0.29), SHELL, (0, 0.035, 0), round=0.018, turn=spin(x=0.07), steps=3)
    colours = ['#fdf6e6', '#fdf6e6', '#e7dcc6', '#8fd0b4', '#dc5a42', '#efbd58']
    with place((0, 0.063, 0), spin(x=0.07)):
        for row in range(4):
            x = -0.37
            while x < 0.35:
                wide = 0.1 if (row, x) in ((1, -0.37), (2, -0.37)) else 0.05
                if row == 3 and abs(x + 0.13) < 0.03:
                    wide = 0.27
                wide = min(wide, 0.375 - x)
                last = x + wide > 0.33
                colour = colours[4] if (row == 1 and last) else colours[5] if (row == 0 and x < -0.35) else colours[3] if wide > 0.2 else colours[2] if x < -0.33 or last else colours[0]
                box((wide - 0.009, 0.026, 0.048), colour, (x + wide / 2, 0.008, -0.092 + row * 0.061), round=0.008, steps=2)
                x += wide


# It has heard it all.
def duck():
    blob([((0, 0.075, 0), 0.085, (1, 0.82, 1.2)), ((0, 0.115, -0.085), 0.035, (0.9, 0.9, 1.1)), ((0, 0.185, 0.035), 0.062, (1, 1, 1))], '#f7c93e', fine=0.011, soft=4, rough=0.4)
    for x in (-1, 1):
        lathe([(0.003, -0.065), (0.028, -0.02), (0.034, 0.02), (0.003, 0.05)], '#eeb82c', (x * 0.08, 0.085, -0.01), turn=spin(z=x * 0.2) @ Matrix.Diagonal((0.4, 1, 1, 1)) @ spin(x=1.9), sides=12, angle=180, rough=0.4)
        ball(0.01, INK, (x * 0.028, 0.2, 0.088), sides=8, rough=0.2)
    for y in (0.0, 0.012):
        lathe([(0.003, 0), (0.03, 0.006), (0.003, 0.012)], '#e8772e', (0, 0.17 + y, 0.105), turn=Matrix.Diagonal((1, 1, 1.15, 1)), sides=12, angle=180)


def lamp():
    lathe([(0.13, 0), (0.135, 0.02), (0.11, 0.04), (0.03, 0.055)], GOLD, round=0.008, rough=0.32)
    points = [(0, 0.05, 0), (0.1, 0.36, 0), (-0.13, 0.64, 0)]
    for a, b in zip(points, points[1:]):
        for z in (-0.022, 0.022):
            pipe([(a[0], a[1], z), (b[0], b[1], z)], 0.0105, GOLD, 0.32, sharp=True, around=2)
    for x, y, z in points:
        rod(0.026, 0.07, '#c99433', (x, y, 0), turn=FACING, sides=16, round=0.006, rough=0.32)
    with place((-0.17, 0.655, 0), spin(z=-0.75)):
        lathe([(0.175, -0.15), (0.17, -0.12), (0.09, 0.02), (0.04, 0.06), (0.03, 0.1)], RED, round=0.006, rough=0.35, sides=40)
        ball(0.062, '#fff0c0', (0, -0.115, 0), glow=1.0, sides=16, lamp=True)
        light((0, -0.3, 0), '#ffc476', 1.1)


def chair():
    for k in range(5):
        way = k / 5 * math.tau + 0.3
        x, z = math.cos(way), math.sin(way)
        pipe([(0, 0.16, 0), (x * 0.17, 0.14, z * 0.17), (x * 0.3, 0.1, z * 0.3)], 0.023, INK)
        for side in (-0.02, 0.02):
            rod(0.036, 0.018, '#55495a', (x * 0.31 - z * side, 0.037, z * 0.31 + x * side), turn=spin(y=math.pi / 2 - way) @ spin(z=math.pi / 2), sides=16, round=0.006)
    rod(0.032, 0.4, METAL, (0, 0.33, 0), rough=0.35)
    rod(0.05, 0.16, INK, (0, 0.24, 0))
    box((0.58, 0.13, 0.56), RED, (0, 0.58, 0), round=0.06, steps=5, rough=0.9)
    # A knitted cushion: rows of small stitches.
    def soft(u, v):
        a, b = (u - 0.5) * 2, (v - 0.5) * 2
        full = max(0, 1 - a ** 4) ** 0.5 * max(0, 1 - b ** 4) ** 0.5
        return (a * 0.235, 0.645 + 0.06 * full + 0.008 * full * math.sin(v * 13 * math.tau) * math.cos(u * 11 * math.tau), b * 0.225)
    sheet(soft, 44, 52, lambda i, k: '#f7ecd6' if k // 6 % 3 == 1 else '#e8a87c' if k // 6 % 3 else '#f0c08a', rough=0.95)
    pipe([(0, 0.54, 0.2), (0.02, 0.62, 0.34), (0.03, 0.88, 0.35)], 0.026, INK)
    with place((0.03, 0.97, 0.3), spin(x=0.1)):
        box((0.54, 0.46, 0.11), RED, (0, 0, 0), round=0.052, steps=5, rough=0.9)
        for x in (-0.13, 0.13):
            for y in (-0.09, 0.09):
                for z in (-0.056, 0.056):
                    ball(0.018, '#b8432f', (x, y, z), squash=1, sides=10)
    # A jumper left over its back.
    def jumper(u, v):
        way = (v - 0.5) * 2
        far = abs(way)
        return ((u - 0.5) * (0.36 + 0.03 * math.sin(v * 9)), 1.215 - max(0, far - 0.13) * 0.44 + 0.006 * math.sin(u * 30), 0.3 + math.copysign(min(far * 0.7, 0.092), way) + 0.008 * math.sin(u * 14 + v * 5) - (1.0 - 0.97) * way)
    sheet(jumper, 28, 30, lambda i, k: CREAM if k in (6, 7, 9, 10) else '#4c7f8c', thick=0.022, rough=0.95)


def build():
    tile('#8a5230', '#a06b3f')
    planks(['#d9a467', '#d29a5b', '#dfae74', '#cf9558'], '#b57f45')
    # A braided rug.
    for ring in range(11):
        r = 0.1 + ring * 0.075
        colour = [TEAL, CREAM, TEAL, '#3d8d92', '#e58f7a'][ring % 5]
        pipe([(0.02 + math.cos(k / 48 * math.tau) * r, 0.052 + 0.004 * (k % 2), 0.47 + math.sin(k / 48 * math.tau) * r) for k in range(48)], 0.034, colour, 0.95, steps=2, around=1, ring=True)
    # The desk.
    box((2.4, 0.1, 1.0), WOOD, (0, 1.03, -0.84), round=0.035)
    with printed():
        for k in range(12):
            long = random.uniform(0.2, 0.7)
            chip((long, 0.004, 0.008), '#8d4f2c', (random.uniform(-0.8, 0.8), 1.081, -1.27 + k * 0.077))
    for x, z in ((-1.08, -1.2), (-1.08, -0.48)):
        rod(0.045, 0.95, WOOD_DARK, (x, 0.51, z), top=0.065)
    box((0.06, 0.12, 0.7), WOOD_DARK, (-1.08, 0.9, -0.84), round=0.012)
    box((0.7, 0.93, 0.86), WOOD, (0.8, 0.52, -0.84), round=0.03)
    for k in range(3):
        y = 0.82 - k * 0.29
        box((0.6, 0.25, 0.04), '#bd754a', (0.8, y, -0.41), round=0.016)
        box((0.5, 0.16, 0.012), '#c98455', (0.8, y, -0.39), round=0.005, steps=1)
        pipe([(0.71, y + 0.01, -0.385), (0.72, y - 0.01, -0.345), (0.88, y - 0.01, -0.345), (0.89, y + 0.01, -0.385)], 0.0115, GOLD, 0.32, around=2)
    # A drawer that won't quite shut.
    sheet(lambda u, v: (0.62 + u * 0.22, 0.655 + 0.035 * math.sin(v * 3 + 0.4) + 0.012 * math.sin(u * 8), -0.42 + v * 0.13), 8, 6, PAPER, thick=0.006)
    with place((-0.28, 1.08, -0.95)):
        computer()
    with place((-0.26, 1.08, -0.53)):
        keyboard()
    # The mouse, on a mat.
    slab(rounded(0.36, 0.3, 0.05), 0.012, '#3d8d92', (0.34, 1.08, -0.54), round=0.003)
    with place((0.33, 1.092, -0.54), spin(y=0.15)):
        blob([((0, 0.015, 0), 0.05, (0.95, 0.75, 1.35))], SHELL, fine=0.01, soft=2)
        chip((0.004, 0.012, 0.045), '#9c8c70', (0, 0.05, -0.035), spin(x=-0.25))
        chip((0.012, 0.012, 0.02), RED, (0, 0.056, -0.025), spin(x=-0.2))
    pipe([(0.32, 1.1, -0.6), (0.36, 1.095, -0.75), (0.24, 1.095, -0.92), (0.05, 1.1, -1.12)], 0.008, INK, around=1)
    with place((0.36, 1.064, -0.98), spin(y=0.7), 1.15):
        duck()
    with place((1.02, 1.08, -1.14), spin(y=0.85), 1.05):
        lamp()
    with place((0.66, 1.08, -1.14)):
        cup(0.075, 0.16, '#5a8fb0')
        for k, colour in enumerate((RED, GOLD, LEAF_DARK, '#e58f5a', INK)):
            with place((math.cos(k * 1.3) * 0.032, 0.05, math.sin(k * 1.3) * 0.032), spin(x=0.16 * math.sin(k * 1.3), z=-0.16 * math.cos(k * 1.3))):
                rod(0.0115, 0.24, colour, (0, 0.12, 0), sides=8, round=0)
                lathe([(0.0115, 0.24), (0.002, 0.275)], '#f0d7ae', sides=8)
                ball(0.0045, INK, (0, 0.274, 0), sides=6)
    with place((0.62, 1.08, -0.62), spin(y=0.5)):
        cup(0.07, 0.14, RED, handle=RED, inside='#5c3a24')
        flower((0, 0.075, 0.072), 0.032, CREAM, turn=FACING, petals=5)
    # Notes on the case, and paper to write on.
    for k, (x, y, colour) in enumerate(((-0.72, 1.62, '#f6d873'), (-0.72, 1.47, '#f0a49a'))):
        with place((-0.28 - 0.415, y, -0.95 + k * 0.03), spin(y=-math.pi / 2, x=0.12)):
            chip((0.13, 0.13, 0.006), colour)
            with printed():
                for row in range(3):
                    chip((0.08 - row * 0.015, 0.006, 0.004), '#7a6a4c', (-0.01, 0.03 - row * 0.03, 0.005))
    with place((0.92, 1.083, -0.6), spin(y=-0.2)):
        for k in range(3):
            chip((0.24, 0.005, 0.32), '#fffaf0' if k % 2 == 0 else '#f0e4cc', (0, k * 0.0055, 0), spin(y=k * 0.07))
        with printed():
            for k in range(6):
                chip((random.uniform(0.09, 0.17), 0.003, 0.007), '#8a93a0', (-0.01, 0.017, -0.11 + k * 0.036), spin(y=0.14))
    # Books under the window side, and one more on its own.
    with place((-1.0, 1.08, -1.05), spin(y=0.1)):
        for k, (colour, band) in enumerate(((TEAL, GOLD), (RED, CREAM), ('#efbd58', '#8a5a2c'), ('#7c5492', GOLD))):
            book((0, 0.035 + k * 0.062, 0), (0.3 - k * 0.02, 0.06, 0.4 - k * 0.025), colour, spin(y=(-0.12, 0.1, -0.02, 0.22)[k]), band=band)
        with place((0.0, 0.25, 0.0), None, 0.5):
            pot('#e9d9bd', 1.0)
            ball(0.17, '#6fae68', (0, 0.42, 0), squash=1.25, sides=20)
            for k in range(10):
                way = k / 10 * math.tau
                pipe([(math.cos(way) * 0.1, 0.24, math.sin(way) * 0.1), (math.cos(way) * 0.176, 0.42, math.sin(way) * 0.176), (math.cos(way) * 0.09, 0.6, math.sin(way) * 0.09)], 0.011, '#94cc85', around=1)
            flower((0.03, 0.635, 0.02), 0.11, PINK)
    with place((0.05, 0.03, 0.42), spin(y=0.35)):
        chair()
    # A bin, and what missed it.
    with place((-1.12, 0.03, 0.62)):
        lathe([(0.16, 0), (0.21, 0.4), (0.225, 0.4), (0.225, 0.43), (0.2, 0.43), (0.15, 0.03)], '#5a8fb0', round=0.005, steps=1, sides=36)
        for k in range(12):
            way = k / 12 * math.tau
            pipe([(math.cos(way) * 0.167, 0.03, math.sin(way) * 0.167), (math.cos(way) * 0.211, 0.39, math.sin(way) * 0.211)], 0.007, '#7dafcc', steps=1, around=0)
        for k in range(4):
            paper = ball(0.085, '#fffaf0', (math.cos(k * 1.7) * 0.125, 0.38 + 0.03 * (k % 2), math.sin(k * 1.7) * 0.125), sides=12)
            for point in paper.data.vertices:
                point.co *= 0.95 + 0.42 * noise.noise(point.co * 20 + Vector((k * 3, 0, 0)))
    missed = ball(0.08, '#fffaf0', (-0.78, 0.1, 0.95), sides=12)
    for point in missed.data.vertices:
        point.co *= 0.95 + 0.42 * noise.noise(point.co * 20)
    plant((1.12, 0.035, 0.98), 1.2, '#e9d9bd')
    with printed():
        for k in range(12):
            way = k / 12 * math.tau
            chip((0.03, 0.03, 0.008), RED if k % 2 else TEAL, (1.12 + math.cos(way) * 0.203, 0.2, 0.98 + math.sin(way) * 0.203), spin(y=math.pi / 2 - way) @ spin(x=-0.2, z=0.785))
    # Slippers.
    for x, z, way in ((0.98, 0.14, 0.3), (1.2, 0.2, 0.05)):
        with place((x, 0.035, z), spin(y=way)):
            slab(rounded(0.15, 0.34, 0.07), 0.03, '#f0c08a', round=0.01)
            blob([((0, 0.045, 0.085), 0.075, (1.02, 0.75, 1.15))], '#4c7f8c', fine=0.012, soft=3)
            ball(0.026, CREAM, (0, 0.105, 0.11), sides=10)
