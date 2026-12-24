# Money: a pig that saves, and a table's worth of counting.

from shapes import *

PIG, PIG_DARK, COIN, COIN_DARK, COPPER = '#f3a7a0', '#e08a86', '#f2c14e', '#d99f2e', '#d18a55'


def coin(at, r=0.1, turn=None, colour=COIN, thick=0.026):
    dark = COIN_DARK if colour == COIN else mix(colour, '#000000', 0.2)
    with place(at, turn):
        rod(r, thick, colour, round=0.006, sides=28, rough=0.3)
        for y in (-1, 1):
            pipe([(math.cos(k / 14 * math.tau) * r * 0.8, y * thick / 2, math.sin(k / 14 * math.tau) * r * 0.8) for k in range(14)], 0.0045, dark, 0.3, steps=2, around=0, ring=True)
        with printed():
            for points in ([(0, 0.36), (0.36, 0), (0, -0.36), (-0.36, 0)],):
                slab([(x * r, z * r) for x, z in points][::-1], 0.006, dark, (0, thick / 2 - 0.001, 0), round=0)


def stack(at, many, r=0.1, colour=COIN):
    for k in range(many):
        coin((at[0] + random.uniform(-0.008, 0.008), at[1] + 0.013 + k * 0.027, at[2] + random.uniform(-0.008, 0.008)), r, spin(y=random.uniform(0, 6)), colour)


def pig():
    # Its legs grow out of it: one shape with the body, so nothing shows between them.
    body = [((0, 0.47, 0), 0.43, (1.0, 0.9, 1.2)), ((0, 0.52, 0.42), 0.27, (1.02, 0.95, 0.8))]
    legs = [((x * (0.235 - 0.02 * k), 0.07 + 0.065 * k, z * (1 - 0.05 * k)), 0.112 + 0.014 * k, (1, 1, 1)) for x in (-1, 1) for z in (-0.27, 0.27) for k in range(5)]
    blob(body + legs, PIG, fine=0.022, soft=9, rough=0.32)
    for x in (-1, 1):
        for z in (-0.27, 0.27):
            lathe([(0.105, 0), (0.119, 0.018), (0.119, 0.062), (0.1, 0.075)], PIG_DARK, (x * 0.235, -0.002, z), sides=24, rough=0.32, round=0.008, steps=2)
        # Ears that fold over.
        with place((x * 0.165, 0.7, 0.42), spin(x=0.45, z=-x * 0.35)):
            sheet(lambda u, v: ((u - 0.5) * 0.24 * (1 - v ** 1.6) + x * 0.03 * v, 0.2 * v - 0.1 * v * v, 0.03 + 0.13 * v * v - 0.06 * (1 - (2 * u - 1) ** 2) * (1 - v)), 10, 10, PIG_DARK, thick=0.03, rough=0.32)
        ball(0.036, INK, (x * 0.125, 0.6, 0.605), squash=1.15, sides=16, rough=0.15)
        ball(0.0115, '#ffffff', (x * 0.125 + 0.013, 0.616, 0.638), sides=8)
        rod(0.045, 0.01, '#ef8f8a', (x * 0.186, 0.5, 0.569), turn=spin(y=x * 0.62) @ FACING, round=0.004, sides=18, rough=0.4)
    lathe([(0.118, 0), (0.128, 0.03), (0.12, 0.085), (0.1, 0.095)], '#f7bdb4', (0, 0.51, 0.59), turn=Matrix.Diagonal((1.15, 0.86, 1, 1)) @ FACING, sides=36, round=0.015, rough=0.32)
    for x in (-0.05, 0.05):
        ball(0.021, '#b85f60', (x, 0.51, 0.676), squash=1.25, sides=12)
    pipe([(-0.06, 0.375, 0.584), (0, 0.352, 0.58), (0.06, 0.375, 0.584)], 0.0095, '#b85f60', steps=5, around=2)
    pipe([(0, 0.52, -0.5), (0.05, 0.58, -0.56), (0.0, 0.63, -0.58), (-0.05, 0.58, -0.6), (0.0, 0.54, -0.64), (0.06, 0.6, -0.68)], 0.021, PIG_DARK, 0.32, steps=8, around=3)
    # The slot, with a coin on its way in.
    box((0.075, 0.03, 0.3), '#8a4a4c', (0, 0.862, -0.02), round=0.012)
    pipe([(math.cos(k / 16 * math.tau) * 0.055, 0.873, -0.02 + math.sin(k / 16 * math.tau) * 0.17) for k in range(16)], 0.011, PIG_DARK, 0.32, steps=3, around=2, ring=True)
    coin((0, 0.99, -0.02), 0.16, spin(z=math.pi / 2), thick=0.034)
    # Painted flowers.
    for up, along in ((0.1, 0.05), (0.42, -0.45), (-0.3, -0.42), (0.75, 0.12)):
        for x in (-1, 1):
            y, z = up * 0.375, along * 0.5
            out = 0.413 * math.sqrt(1 - up * up - along * along)
            faces = Vector((x * out / 0.413 ** 2, y / 0.375 ** 2, z / 0.5 ** 2)).normalized()
            with printed():
                flower((x * out, 0.47 + y, z), 0.085, '#fff3e4', petals=5, turn=Vector((0, 1, 0)).rotation_difference(faces).to_matrix().to_4x4())


def notes(many, colour):
    light_, dark = mix(colour, '#ffffff', 0.5), mix(colour, '#000000', 0.25)
    for k in range(many):
        chip((0.5, 0.008, 0.24), colour if k % 2 else mix(colour, '#ffffff', 0.18), (random.uniform(-0.006, 0.006), 0.005 + k * 0.009, random.uniform(-0.006, 0.006)), spin(y=random.uniform(-0.03, 0.03)))
    top = 0.005 + many * 0.009
    with printed():
        chip((0.45, 0.003, 0.19), light_, (0, top - 0.003, 0))
        chip((0.42, 0.004, 0.16), colour, (0, top - 0.003, 0))
        rod(0.06, 0.004, light_, (0, top, 0), round=0, sides=24)
        flower((0, top + 0.002, 0), 0.04, dark, middle=light_, petals=5)
        for x in (-0.16, 0.16):
            for z in (-0.05, 0.05):
                chip((0.035, 0.004, 0.02), light_, (x, top, z))
    box((0.09, top + 0.012, 0.25), CREAM, (0, top / 2, 0), round=0.003, steps=1) if many > 3 else None


def counter():
    box((0.42, 0.07, 0.58), '#4c7f8c', (0, 0.045, 0), round=0.028, turn=spin(x=0.06), steps=4, rough=0.45)
    with place((0, 0.083, 0), spin(x=0.06)):
        box((0.34, 0.012, 0.12), '#c8dcb8', (0, 0.002, -0.19), round=0.006, rough=0.25)
        for k, bars in enumerate(('1011101', '0111010', '1101111')):
            for (x, z, wide, deep), on in zip(((0, -0.034, 0.03, 0.007), (-0.016, -0.017, 0.007, 0.03), (0.016, -0.017, 0.007, 0.03), (0, 0, 0.03, 0.007), (-0.016, 0.017, 0.007, 0.03), (0.016, 0.017, 0.007, 0.03), (0, 0.034, 0.03, 0.007)), bars):
                if on == '1':
                    chip((wide, 0.004, deep), '#33473a', (0.02 + k * 0.05 + x, 0.009, -0.19 + z))
        for row in range(4):
            for k in range(4):
                colour = RED if (row, k) == (0, 0) else GOLD if k == 3 else CREAM
                box((0.066, 0.03, 0.062), colour, (-0.126 + k * 0.084, 0.008, -0.07 + row * 0.092), round=0.012, steps=3, rough=0.45)


# What went out each month, drawn, and what is left.
def ledger():
    for k in range(3):
        chip((0.62, 0.007, 0.8), '#fffaf0' if k % 2 == 0 else '#ede0c8', (k * 0.004, k * 0.0075, 0), spin(y=(2 - k) * 0.03))
    with printed():
        chip((0.3, 0.004, 0.03), TEAL, (-0.12, 0.02, -0.34))
        for k, (tall, colour) in enumerate(((0.12, '#8fd0b4'), (0.19, '#5a8fb0'), (0.1, '#8fd0b4'), (0.25, RED), (0.16, '#5a8fb0'), (0.21, GOLD))):
            chip((0.055, 0.004, tall), colour, (-0.21 + k * 0.084, 0.021, -0.02 - tall / 2))
        chip((0.54, 0.004, 0.008), INK, (0, 0.021, -0.014))
        for k in range(6):
            chip((random.uniform(0.16, 0.3), 0.004, 0.009), '#8a93a0', (-0.14, 0.02, 0.06 + k * 0.05))
            chip((0.08, 0.004, 0.011), LEAF_DARK if k % 3 else RED, (0.21, 0.02, 0.06 + k * 0.05))


JAR = (-1.08, 0.018, 0.12)


def glass():
    with place(JAR, None, 1.15):
        lathe([(0.17, 0.0), (0.2, 0.02), (0.205, 0.05), (0.205, 0.33), (0.18, 0.39), (0.175, 0.45)], '#cfeaf0', sides=48, angle=180, rough=0.12, clear=0.26)


def build():
    # Marble with gold in it, on a thick green foot.
    box((3, 0.52, 3), '#2f6b5c', (0, -0.33, 0), round=0.2, steps=6)
    box((3.03, 0.05, 3.03), GOLD, (0, -0.13, 0), round=0.022, rough=0.33)
    box((2.94, 0.12, 2.94), '#3c8270', (0, -0.05, 0), round=0.05, steps=4, rough=0.5)
    for way in range(4):
        with place(turn=spin(y=way * math.pi / 2)):
            for k in range(9):
                slab([(0, -0.075), (0.075, 0), (0, 0.075), (-0.075, 0)], 0.012, GOLD if k % 2 else '#58a08c', (-1.16 + k * 0.29, -0.33, 1.495), turn=FACING, round=0.003, rough=0.4)
    def felt(i, k):
        return '#468f7c' if (i + k) % 2 else '#3f8674'
    sheet(lambda u, v: ((u - 0.5) * 2.62, 0.016, (v - 0.5) * 2.62), 14, 14, felt, rough=0.95)
    for side in (-1, 1):
        for start, end in (((-1.36, 0.016, side * 1.36), (1.36, 0.016, side * 1.36)), ((side * 1.36, 0.016, -1.36), (side * 1.36, 0.016, 1.36))):
            pipe([start, end], 0.012, GOLD, 0.33, sharp=True, around=1)
    with place((-0.38, 0.02, -0.42), spin(y=0.62), 1.18):
        pig()
    # Stacks that grow.
    for k, (x, z) in enumerate(((0.62, -1.16), (0.86, -0.98), (1.09, -0.79))):
        stack((x, 0.018, z), 4 + k * 5, 0.11, COIN)
    stack((1.2, 0.018, -0.46), 5, 0.09, COPPER)
    stack((0.86, 0.018, -0.62), 3, 0.09, '#d8d4cc')
    for x, z, r, colour, lean in ((0.36, 0.42, 0.1, COIN, 0), (0.55, 0.34, 0.085, COPPER, 0), (0.45, 0.6, 0.1, COIN, 0.12), (1.27, 0.0, 0.1, COIN, 0), (-1.2, -0.62, 0.09, '#d8d4cc', 0), (-1.06, -0.78, 0.1, COIN, 0.1)):
        coin((x, 0.034 + lean * 0.05, z), r, spin(y=x * 9, z=lean), colour)
    # A jar for something in particular: a small house on its label.
    with place(JAR, None, 1.15):
        for k in range(46):
            ring = k % 9
            coin((math.cos(k * 2.4) * 0.036 * math.sqrt(ring) , 0.035 + k * 0.0067, math.sin(k * 2.4) * 0.036 * math.sqrt(ring)), 0.062, spin(x=random.uniform(-0.45, 0.45), z=random.uniform(-0.45, 0.45)), random.choice([COIN, COIN, COPPER, '#d8d4cc']), 0.02)
        lathe([(0.195, 0.43), (0.2, 0.44), (0.2, 0.5), (0.185, 0.515), (0.003, 0.52)], TEAL, sides=40, rough=0.4)
        with place((0, 0.17, 0), spin(y=0.75)):
            sheet(lambda u, v: (math.sin((u - 0.5) * 1.1) * 0.196, (v - 0.5) * 0.18, math.cos((u - 0.5) * 1.1) * 0.196), 10, 1, PAPER, thick=0.006)
            chip((0.07, 0.055, 0.006), RED, (0, -0.02, 0.201))
            shape('roof', [(-0.05, 0.008, 0.204), (0.05, 0.008, 0.204), (0, 0.05, 0.204)], [(0, 1, 2)], INK)
            chip((0.018, 0.03, 0.006), CREAM, (0, -0.032, 0.203))
    with place((0.96, 0.02, 0.38), spin(y=0.3)):
        notes(9, '#7fb58a')
    with place((1.02, 0.02, 0.72), spin(y=-0.25)):
        notes(3, '#8fb4cc')
    with place((-0.5, 0.02, 0.92), spin(y=0.32)):
        ledger()
    with place((0.32, 0.02, 1.08), spin(y=0.42)):
        counter()
    # A pencil across the paper.
    with place((-0.12, 0.062, 0.98), spin(y=1.0) @ spin(z=math.pi / 2)):
        rod(0.02, 0.5, '#efbd58', sides=6, round=0)
        lathe([(0.02, 0.25), (0.004, 0.31)], '#f0d7ae', sides=6)
        ball(0.0055, INK, (0, 0.311, 0), sides=6)
        rod(0.021, 0.035, METAL, (0, -0.265, 0), sides=12, round=0, rough=0.33)
        rod(0.02, 0.035, PINK, (0, -0.3, 0), sides=12, round=0.006)
    # A mouse that found one of its own.
    with place((1.18, 0.012, 1.16), spin(y=0.8), 1.25):
        grey, soft_ = '#a9a3a8', '#efe3dc'
        blob([((0, 0.074, -0.02), 0.083, (0.92, 1.02, 1)), ((0, 0.18, 0.025), 0.058, (1, 0.95, 1.08))], grey, fine=0.0105, soft=4)
        blob([((0, 0.08, 0.025), 0.055, (0.9, 1.05, 0.9))], soft_, fine=0.01, soft=3)
        for x in (-1, 1):
            rod(0.044, 0.014, grey, (x * 0.055, 0.236, 0.0), turn=spin(y=x * 0.35) @ FACING, sides=20, round=0.005)
            rod(0.03, 0.016, PINK, (x * 0.055, 0.236, 0.003), turn=spin(y=x * 0.35) @ FACING, sides=18, round=0.004)
            ball(0.0095, INK, (x * 0.026, 0.192, 0.08), sides=8, rough=0.2)
            pipe([(x * 0.05, 0.12, 0.03), (x * 0.055, 0.1, 0.075), (x * 0.035, 0.1, 0.1)], 0.0125, grey, around=2)
            ball(0.02, PINK, (x * 0.04, 0.012, 0.045), squash=0.5, sides=10)
        ball(0.009, '#d9706a', (0, 0.176, 0.09), sides=8)
        pipe([(0, 0.03, -0.09), (0.05, 0.015, -0.16), (0.15, 0.012, -0.15), (0.17, 0.015, -0.06)], 0.0085, PINK, around=2)
        coin((0, 0.1, 0.112), 0.05, FACING, thick=0.016)
    # A lantern for when it gets late.
    with place((0.2, 0.01, -1.14)):
        box((0.2, 0.03, 0.2), GOLD, (0, 0.02, 0), round=0.01, rough=0.33)
        box((0.17, 0.24, 0.17), '#ffe2a0', (0, 0.155, 0), round=0.02, glow=0.9, lamp=True)
        for x in (-0.085, 0.085):
            for z in (-0.085, 0.085):
                chip((0.018, 0.25, 0.018), GOLD, (x, 0.155, z), rough=0.33)
        for k in (0, 1):
            chip((0.19, 0.012, 0.012), GOLD, (0, 0.155, 0.088), rough=0.33) if k else chip((0.012, 0.012, 0.19), GOLD, (0.088, 0.155, 0), rough=0.33)
        lathe([(0.14, 0.28), (0.135, 0.3), (0.05, 0.37), (0.03, 0.38)], GOLD, sides=4, rough=0.33, turn=spin(y=math.pi / 4))
        pipe([(-0.045, 0.345, 0), (-0.055, 0.45, 0), (0.055, 0.45, 0), (0.045, 0.345, 0)], 0.009, GOLD, 0.33, around=2)
        light((0.16, 0.3, 0.16), '#ffc870', 0.9)
