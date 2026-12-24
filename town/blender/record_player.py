# Music: a record player on a cupboard full of records, and a frog that likes it.

from shapes import *

SLEEVES = [TEAL, RED, CREAM, GOLD, PLUM, MINT, '#e58f5a', INK, '#5a8fb0', PINK]


def sleeve(at, turn, kind):
    with place(at, turn):
        base = (TEAL, '#e9d9bd', '#4f3766')[kind]
        box((0.6, 0.6, 0.028), base, round=0.005, steps=1)
        if kind == 0:
            rod(0.2, 0.006, GOLD, (0, 0.06, 0.016), turn=FACING, round=0, sides=40)
            for k in range(3):
                sheet(lambda u, v: ((u - 0.5) * 0.59, -0.1 - k * 0.055 + 0.018 * math.sin(u * 13 + k * 1.4) - v * 0.055, 0.0175 + k * 0.001), 24, 1, ('#3d8d92', '#24666e', '#1c4d55')[k], thick=0.002)
            chip((0.24, 0.03, 0.004), CREAM, (-0.13, 0.24, 0.016))
        elif kind == 1:
            for k, colour in enumerate((RED, '#e58f5a', GOLD, MINT)):
                pipe([(math.cos(math.pi * j / 14) * (0.25 - k * 0.05), -0.14 + math.sin(math.pi * j / 14) * (0.25 - k * 0.05), 0.017) for j in range(15)], 0.021, colour, steps=2, around=1)
            chip((0.4, 0.025, 0.004), INK, (0, -0.22, 0.016))
        else:
            for k in range(14):
                rod(0.008 + 0.006 * (k % 3 == 0), 0.005, '#fff3cf', (math.cos(k * 2.4) * 0.07 * math.sqrt(k), 0.03 + math.sin(k * 2.4) * 0.07 * math.sqrt(k), 0.016), turn=FACING, round=0, sides=8)
            rod(0.09, 0.006, '#f0a49a', (0.08, 0.06, 0.016), turn=FACING, round=0, sides=28)
        chip((0.004, 0.59, 0.024), mix(base, '#000000', 0.2), (0.302, 0, 0))


def cupboard():
    for x in (-0.98, 0.98):
        for z in (-0.42, 0.42):
            rod(0.032, 0.2, WOOD_DARK, (x, 0.12, z), top=0.05)
    for y in (0.24, 0.86):
        box((2.16, 0.07, 1.06), WOOD, (0, y, 0), round=0.025)
    for x in (-1.04, -0.35, 0.35, 1.04):
        box((0.06, 0.58, 1.02), WOOD, (x, 0.55, 0), round=0.014)
    box((2.06, 0.56, 0.04), WOOD_DARK, (0, 0.55, -0.48), round=0.01)
    with printed():
        for k in range(12):
            chip((random.uniform(0.2, 0.7), 0.004, 0.008), '#8d4f2c', (random.uniform(-0.75, 0.75), 0.897, -0.46 + k * 0.083))
    for left in (-1.0, -0.31, 0.39):
        x = left
        while x < left + 0.57:
            wide, high = random.uniform(0.026, 0.042), 0.5 + random.uniform(-0.03, 0.012)
            colour = random.choice(SLEEVES)
            box((wide * 0.86, high, 0.8), colour, (x + wide / 2, 0.274 + high / 2, 0.03 + random.uniform(-0.03, 0.05)), round=0.004, steps=1)
            x += wide


def player():
    box((1.16, 0.16, 0.86), WOOD_DARK, (0, 0.1, 0), round=0.035, steps=4)
    box((1.1, 0.02, 0.8), CREAM, (0, 0.185, 0), round=0.008, rough=0.4)
    for x in (-0.48, 0.48):
        for z in (-0.33, 0.33):
            rod(0.05, 0.03, INK, (x, 0.012, z), sides=20)
    rod(0.39, 0.03, METAL, (-0.13, 0.205, 0), sides=72, rough=0.33)
    grooves, r = [(0.375, 0.0)], 0.375
    while r > 0.16:
        grooves += [(r, 0.02), (r - 0.012, 0.02), (r - 0.014, 0.0165), (r - 0.016, 0.02)]
        r -= 0.023
    lathe(grooves + [(0.15, 0.02)], '#201d27', (-0.13, 0.22, 0), sides=72, rough=0.28, angle=20)
    rod(0.14, 0.012, RED, (-0.13, 0.243, 0), round=0.004, sides=48)
    rod(0.095, 0.012, CREAM, (-0.13, 0.246, 0), round=0.003, sides=36)
    for k in range(3):
        chip((0.09, 0.003, 0.009), INK, (-0.13, 0.253, 0.035 + k * 0.016))
    flower((-0.13, 0.252, -0.045), 0.034, RED, petals=5)
    rod(0.013, 0.05, METAL, (-0.13, 0.265, 0), round=0.005, rough=0.3)
    # The arm.
    rod(0.08, 0.05, METAL, (0.42, 0.21, -0.28), rough=0.33)
    rod(0.034, 0.12, INK, (0.42, 0.26, -0.28))
    rod(0.036, 0.09, METAL, (0.43, 0.3, -0.385), turn=spin(x=math.pi / 2), rough=0.33)
    pipe([(0.43, 0.3, -0.36), (0.42, 0.305, -0.2), (0.38, 0.29, 0.06), (0.2, 0.272, 0.2)], 0.016, METAL, 0.3)
    box((0.07, 0.034, 0.11), RED, (0.175, 0.262, 0.215), round=0.012, turn=spin(y=-0.95))
    for k, colour in enumerate((RED, METAL, METAL)):
        rod(0.032, 0.035, colour, (0.3 + k * 0.085, 0.21, 0.34), round=0.01, sides=24, rough=0.33)
    box((0.03, 0.02, 0.16), '#cdc2b2', (0.49, 0.2, 0.12), round=0.005)
    box((0.05, 0.03, 0.03), INK, (0.49, 0.212, 0.15), round=0.006, steps=2)
    ball(0.012, '#ffb45c', (-0.5, 0.2, 0.35), sides=10, glow=1.0)


def speaker(at, way, tall=1.1):
    with place(at, spin(y=way)):
        box((0.5, tall, 0.44), WOOD_DARK, (0, tall / 2 + 0.05, 0), round=0.035, steps=4)
        box((0.43, tall - 0.08, 0.03), '#40343e', (0, tall / 2 + 0.05, 0.215), round=0.012)
        for x in (-0.18, 0.18):
            for z in (-0.15, 0.15):
                rod(0.03, 0.05, INK, (x, 0.028, z), sides=16)
        for y, r in ((0.36, 0.17), (0.78, 0.095)):
            lathe([(r, 0), (r, 0.03), (r * 0.88, 0.036), (r * 0.82, 0.02), (r * 0.74, 0.026), (r * 0.66, 0.016), (r * 0.35, -0.02)], '#6b6078', (0, y, 0.225), turn=FACING, round=0.003, steps=1)
            ball(r * 0.34, GOLD, (0, y, 0.228), squash=0.7, rough=0.33)
            for k in range(6):
                turn = k / 6 * math.tau
                rod(0.009, 0.01, METAL, (math.cos(turn) * r * 0.94, y + math.sin(turn) * r * 0.94, 0.26), turn=FACING, round=0, sides=8, rough=0.33)
        rod(0.04, 0.012, INK, (0, tall - 0.06, 0.228), turn=FACING, sides=20)
        chip((0.1, 0.022, 0.006), GOLD, (0.12, 0.13, 0.232), rough=0.33)


# It sits on the loudspeaker, where it is loudest.
def frog():
    green, belly = '#7dbb5c', '#e6eab8'
    blob([((0, 0.1, 0), 0.115, (1.1, 0.88, 1)), ((0, 0.215, 0.025), 0.1, (1.22, 0.8, 1)), ((-0.06, 0.285, 0.035), 0.042, (1, 1, 1)), ((0.06, 0.285, 0.035), 0.042, (1, 1, 1)),
          ((-0.11, 0.05, 0.05), 0.062, (0.9, 0.8, 1.35)), ((0.11, 0.05, 0.05), 0.062, (0.9, 0.8, 1.35))], green, fine=0.012, soft=5, rough=0.5)
    blob([((0, 0.1, 0.04), 0.092, (0.95, 0.9, 0.95))], belly, fine=0.012, soft=3, rough=0.6)
    for x in (-1, 1):
        # Eyes shut: it listens.
        pipe([(x * 0.06 - 0.022, 0.29, 0.073), (x * 0.06, 0.279, 0.08), (x * 0.06 + 0.022, 0.29, 0.073)], 0.0065, INK, steps=4, around=1)
        rod(0.017, 0.005, '#f2a58e', (x * 0.088, 0.215, 0.092), turn=spin(y=x * 0.75) @ FACING, round=0, sides=12)
        pipe([(x * 0.08, 0.13, 0.07), (x * 0.1, 0.07, 0.12), (x * 0.075, 0.015, 0.13)], 0.018, green, 0.5, around=2)
        for toe in (-1, 0, 1):
            ball(0.0145, green, (x * 0.075 + toe * 0.022, 0.01, 0.15), sides=8, rough=0.5)
            ball(0.0165, green, (x * 0.135 + toe * 0.026, 0.01, 0.145), sides=8, rough=0.5)
        # Headphones.
        rod(0.052, 0.04, RED, (x * 0.135, 0.22, 0.01), turn=spin(z=math.pi / 2), sides=24, round=0.014)
        rod(0.046, 0.03, INK, (x * 0.118, 0.22, 0.01), turn=spin(z=math.pi / 2), sides=24, round=0.01)
    pipe([(math.cos(math.pi * k / 10) * 0.146, 0.23 + math.sin(math.pi * k / 10) * 0.125, 0.005) for k in range(11)], 0.013, INK, around=2)
    pipe([(-0.045, 0.2, 0.121), (0, 0.186, 0.128), (0.045, 0.2, 0.121)], 0.0055, '#3d6b35', steps=4, around=1)


def guitar():
    outline = []
    for k in range(48):
        way = k / 48 * math.tau
        y = -math.cos(way)
        outline.append((math.sin(way) * (0.215 - 0.055 * y - 0.052 * math.exp(-((y - 0.12) / 0.26) ** 2)), y * 0.33))
    with place((0, 0.36, 0), spin(x=math.pi / 2)):
        slab([(x, -z) for x, z in outline][::-1], 0.12, '#c9763a', (0, -0.06, 0), round=0.018)
        slab([(x * 0.94, -z * 0.95) for x, z in outline][::-1], 0.008, '#eebb72', (0, 0.058, 0), round=0.002)
        rod(0.068, 0.008, '#3a2620', (0, 0.066, -0.05), round=0, sides=28)
        pipe([(math.cos(k / 24 * math.tau) * 0.08, 0.067, -0.05 + math.sin(k / 24 * math.tau) * 0.08) for k in range(24)], 0.005, TEAL, steps=2, around=1, ring=True)
        box((0.15, 0.02, 0.03), WOOD_DARK, (0, 0.074, 0.15), round=0.005, steps=1)
        box((0.056, 0.04, 0.66), WOOD_DARK, (0, 0.055, -0.55), round=0.01, steps=2)
        for k in range(9):
            chip((0.057, 0.004, 0.006), METAL, (0, 0.077, -0.3 - k * 0.058), rough=0.33)
        box((0.1, 0.035, 0.17), '#c9763a', (0, 0.045, -0.95), round=0.012, steps=2)
        for k in range(6):
            x = -0.02 + k * 0.008
            pipe([(x * 1.4, 0.086, 0.15), (x, 0.082, -0.88)], 0.0014, '#f3ead8', steps=1, around=0)
            ball(0.013, METAL, (math.copysign(0.064, k - 2.5), 0.045, -0.9 - (k % 3) * 0.045), sides=8, rough=0.33)
    # What it stands in.
    for x in (-1, 1):
        pipe([(0, 0.42, -0.1), (x * 0.1, 0.12, -0.05), (x * 0.17, 0.01, 0.12)], 0.013, INK, around=2)
        pipe([(x * 0.1, 0.12, -0.05), (x * 0.11, 0.06, 0.08), (x * 0.11, 0.1, 0.1)], 0.012, INK, around=2)
    pipe([(0, 0.42, -0.1), (0, 0.2, -0.17), (0, 0.01, -0.25)], 0.013, INK, around=2)


def mushroom():
    lathe([(0.1, 0), (0.105, 0.015), (0.06, 0.05), (0.05, 0.18), (0.055, 0.22)], '#f7ecd6', sides=32, angle=180, rough=0.4)
    lathe([(0.05, 0.2), (0.175, 0.21), (0.19, 0.24), (0.16, 0.31), (0.09, 0.36), (0.003, 0.375)], '#f2905e', sides=40, angle=180, glow=0.85, lamp=True, rough=0.4)
    for k in range(7):
        way, up = k * 2.4, 0.3 + 0.13 * (k % 3)
        ball(0.024, '#fff3df', (math.cos(way) * 0.185 * math.cos(up), 0.235 + 0.135 * math.sin(up), math.sin(way) * 0.185 * math.cos(up)), squash=0.7, sides=10, glow=0.6, lamp=True)
    light((0.05, 0.42, 0.2), '#ffa25e', 1.0)


def tape(at, turn, colour):
    with place(at, turn):
        box((0.2, 0.028, 0.13), colour, round=0.008, steps=2)
        chip((0.16, 0.004, 0.075), CREAM, (0, 0.014, -0.008))
        chip((0.09, 0.005, 0.026), INK, (0, 0.015, 0.0))
        for x in (-0.028, 0.028):
            rod(0.012, 0.006, '#fdf6e6', (x, 0.017, 0), round=0, sides=10)


def build():
    tile('#a86d25', '#d9a43e')
    planks(['#f0c46b', '#ebbb5d', '#f3cb79', '#e8b656'], '#cf9a3e')
    # A rug, half round, with rays.
    for ring, colour in enumerate((RED, '#f6d9a0', '#e58f5a', '#f6d9a0', TEAL)):
        r = 0.92 - ring * 0.17
        slab([(0.35, 0.0)] + [(0.35 + math.cos(math.pi * k / 40) * r, math.sin(math.pi * k / 40) * r) for k in range(41)][::-1], 0.012 + ring * 0.006, colour, (0, 0.036, 0.1), round=0.003, rough=0.95)
    for k in range(34):
        way = math.pi * (k + 0.5) / 34
        chip((0.07, 0.01, 0.016), CREAM, (0.35 + math.cos(way) * 0.95, 0.042, 0.1 + math.sin(way) * 0.95), spin(y=-way))
    with place((-0.2, 0, -0.82)):
        cupboard()
    with place((-0.32, 0.895, -0.82)):
        player()
    with place((0.52, 0.895, -0.98)):
        mushroom()
    speaker((1.17, 0.035, -0.88), -0.2)
    with place((1.17, 1.185, -0.86), spin(y=0.45), 1.12):
        frog()
    speaker((-1.13, 0.035, 0.42), 0.55, 0.96)
    with place((-1.1, 1.045, 0.42), spin(y=0.6)):
        plant((0, 0, 0), 0.55, '#e9d9bd')
    with place((0.93, 0.04, 0.0), spin(y=0.75) @ spin(x=-0.1), 1.05):
        guitar()
    sleeve((-0.45, 0.32, -0.16), spin(x=-0.2), 0)
    sleeve((-0.12, 0.315, -0.09), spin(x=-0.24, z=0.03), 1)
    with place((0.42, 0.072, 0.66), spin(y=0.35)):
        sleeve((0, 0.012, 0), spin(x=-math.pi / 2), 2)
        # A record that is halfway out of it.
        lathe([(0.28, 0), (0.28, 0.008), (0.1, 0.01)], '#201d27', (-0.2, 0.004, 0.03), sides=56, rough=0.28, round=0.002, steps=1)
    tape((-0.32, 0.048, 0.86), spin(y=0.5), '#5a8fb0')
    tape((-0.55, 0.048, 1.05), spin(y=-0.25), RED)
    tape((-0.5, 0.077, 1.0), spin(y=0.2), '#efe0c4')
    # Notes that float up from the record.
    for x, y, z, way, colour in ((-0.72, 1.55, -0.72, 0.6, TEAL), (-0.42, 1.78, -0.86, 0.9, RED)):
        with place((x, y, z), spin(y=way, z=-0.12)):
            for side in (-1, 1):
                lathe([(0.003, -0.03), (0.044, 0), (0.003, 0.03)], colour, (side * 0.07, 0, 0), turn=spin(z=0.35), sides=16, angle=180)
                pipe([(side * 0.07 + 0.036, 0.005, 0), (side * 0.07 + 0.036, 0.2, 0)], 0.009, colour, sharp=True, around=1)
            box((0.16, 0.04, 0.022), colour, (0.036, 0.195, 0), round=0.006, steps=2, turn=spin(z=0.08))
