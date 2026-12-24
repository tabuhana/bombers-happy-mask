# Games: a television with a game on it, and somebody who waits for you to play.

from shapes import *

MINT_DARK = '#6fae95'
SPACE = ['0011100', '0111110', '1101011', '1111111', '0101010']


# A picture of small squares, lying flat.
def squares(rows, colours, size, at, turn=None, thick=0.006, **more):
    with place(at, turn):
        for y, row in enumerate(rows):
            for x, one in enumerate(row):
                if one in colours:
                    chip((size, thick, size), colours[one], ((x - (len(row) - 1) / 2) * size, 0, (y - (len(rows) - 1) / 2) * size), **more)


def rug():
    box((2.56, 0.04, 2.3), GOLD, (0, 0.02, 0.12), round=0.018, rough=0.95)
    box((2.38, 0.02, 2.12), CREAM, (0, 0.04, 0.12), round=0.008, rough=0.95)
    box((2.26, 0.02, 2.0), '#6b4582', (0, 0.046, 0.12), round=0.008, rough=0.95)
    with printed():
        # Round its edge, and small things in the middle.
        for k in range(26):
            for z in (-0.79, 1.03):
                if k % 2:
                    chip((0.05, 0.004, 0.05), '#efbd58', (-1.05 + k * 0.084, 0.058, z), spin(y=0.785), rough=0.95)
        for k in range(20):
            for x in (-1.05, 1.05):
                if k % 2:
                    chip((0.05, 0.004, 0.05), '#efbd58', (x, 0.058, -0.68 + k * 0.084), spin(y=0.785), rough=0.95)
        heart = ['0110110', '1111111', '1111111', '0111110', '0011100', '0001000']
        star = ['0001000', '0011100', '1111111', '0111110', '0110110']
        for x, z, rows, colour in ((0.05, 0.1, SPACE, MINT), (0.8, -0.35, heart, '#f0776f'), (-0.72, -0.35, star, GOLD), (0.78, 0.74, SPACE, '#f0a49a'), (-0.05, 0.86, heart, MINT)):
            squares(rows, {'1': colour}, 0.038, (x, 0.058, z), rough=0.95)
    for k in range(30):
        for x in (-1.3, 1.3):
            chip((0.07, 0.012, 0.02), CREAM, (x, 0.012, -1.0 + k * 0.077))


def television():
    box((1.38, 1.04, 0.62), MINT, (0, 0, 0), round=0.15, steps=7)
    box((0.7, 0.62, 0.2), MINT_DARK, (0, 0, -0.29), round=0.08, steps=4)
    box((1.0, 0.8, 0.08), CREAM, (-0.13, 0, 0.29), round=0.036, steps=4)
    box((0.88, 0.68, 0.06), INK, (-0.13, 0, 0.315), round=0.028, steps=4)
    with place((-0.13, 0, 0.345)):
        box((0.8, 0.6, 0.02), '#79c4d8', round=0.008, glow=0.55)
        with printed():
            # Clouds, hills, ground, and who runs over it.
            for x, y, wide in ((-0.22, 0.2, 3), (0.06, 0.13, 2)):
                for k in range(wide):
                    chip((0.05, 0.05, 0.006), '#ffffff', (x + k * 0.05, y, 0.012), glow=0.6)
                chip((0.05, 0.05, 0.006), '#ffffff', (x + 0.05, y + 0.05, 0.012), glow=0.6)
            for x, steps, colour in ((-0.26, 4, '#58a98a'), (0.24, 5, '#4a9a7c')):
                for k in range(steps):
                    wide = (steps - k) * 0.1 - 0.05
                    chip((wide, 0.05, 0.006), colour, (x if wide < 0.3 else x * (0.4 / max(0.4, abs(x) + wide / 2)), -0.175 + k * 0.05, 0.011), glow=0.4)
            for k in range(16):
                chip((0.05, 0.05, 0.008), '#8fd06a' if k % 2 else '#7fc25c', (-0.375 + k * 0.05, -0.225, 0.013), glow=0.45)
                chip((0.05, 0.05, 0.008), '#b0703f' if k % 2 else '#a3653a', (-0.375 + k * 0.05, -0.275, 0.013), glow=0.35)
            for k in range(3):
                chip((0.05, 0.05, 0.008), '#e8a04a', (0.0 + k * 0.05, -0.02, 0.014), glow=0.5)
                rod(0.018, 0.008, '#ffe07a', (0.0 + k * 0.05, 0.045, 0.014), turn=FACING, round=0, sides=10, glow=0.8)
            squares(['0110', '1111', '1212', '1111', '1001'], {'1': '#e2503f', '2': '#ffffff'}, 0.025, (-0.17, -0.137, 0.016), FACING, glow=0.55)
            for k in range(3):
                squares(['101', '111', '010'], {'1': '#f0565a'}, 0.013, (-0.34 + k * 0.055, 0.25, 0.016), FACING, glow=0.7)
        light((0.0, 0.0, 0.5), '#8fd8ea', 0.8)
    for y in (0.22, 0.04):
        rod(0.066, 0.05, CREAM, (0.475, y, 0.32), turn=FACING, sides=28)
        rod(0.045, 0.03, GOLD, (0.475, y, 0.355), turn=FACING, sides=24, rough=0.32)
        for k in range(9):
            way = (k / 8 - 0.5) * 4.6
            chip((0.006, 0.014, 0.004), INK, (0.475 + math.sin(way) * 0.085, y + math.cos(way) * 0.085, 0.312), spin(z=-way))
        chip((0.012, 0.04, 0.01), INK, (0.475, y + 0.014, 0.372))
    for k in range(5):
        box((0.13, 0.014, 0.02), '#5d9c83', (0.475, -0.1 - k * 0.036, 0.312), round=0.005, steps=2)
    ball(0.013, '#ff8a6a', (0.475, -0.31, 0.315), sides=10, glow=1.0)
    lathe([(0.13, 0), (0.12, 0.03), (0.07, 0.06)], INK, (0, 0.52, 0), round=0.012)
    for x in (-1, 1):
        pipe([(x * 0.03, 0.56, 0), (x * 0.2, 0.84, -0.015)], 0.014, METAL, 0.32, sharp=True)
        pipe([(x * 0.2, 0.84, -0.015), (x * 0.37, 1.12, -0.03)], 0.009, METAL, 0.32, sharp=True)
        ball(0.034, RED, (x * 0.375, 1.13, -0.03), sides=16)


# A box of a game, seen from its side or its front.
def cartridge(at, colour, turn=None):
    with place(at, turn):
        box((0.17, 0.2, 0.035), colour, round=0.01, steps=2)
        chip((0.12, 0.1, 0.004), CREAM, (0, 0.025, 0.018))
        chip((0.12, 0.045, 0.005), mix(colour, '#ffffff', 0.35), (0, 0.045, 0.0185))
        rod(0.018, 0.005, GOLD, (0.02, 0.012, 0.0185), turn=FACING, round=0, sides=10)
        for k in range(4):
            chip((0.012, 0.03, 0.004), mix(colour, '#000000', 0.25), (-0.045 + k * 0.03, -0.075, 0.018))


def cupboard():
    for x in (-0.95, 0.95):
        for z in (-0.24, 0.24):
            rod(0.03, 0.16, WOOD_DARK, (x, 0.09, z), top=0.045)
    for y in (0.19, 0.63):
        box((2.2, 0.06, 0.74), WOOD, (0, y, 0), round=0.022)
    for x in (-1.07, -0.36, 0.36, 1.07):
        box((0.05, 0.42, 0.7), WOOD, (x, 0.41, 0), round=0.012)
    box((2.1, 0.4, 0.03), WOOD_DARK, (0, 0.41, -0.33), round=0.005)
    # Left: a door. Right: games side by side. In the middle: what plays them.
    box((0.665, 0.39, 0.03), '#bd754a', (-0.715, 0.41, 0.33), round=0.012)
    box((0.5, 0.25, 0.012), '#c98455', (-0.715, 0.41, 0.346), round=0.005, steps=1)
    ball(0.026, GOLD, (-0.49, 0.41, 0.362), rough=0.35)
    colours = [RED, TEAL, GOLD, PLUM, '#5a8fb0', '#e58f5a', LEAF_DARK, INK, PINK, MINT]
    x = 0.42
    for k in range(11):
        wide = random.uniform(0.042, 0.06)
        high = random.uniform(0.26, 0.32)
        box((wide * 0.9, high, 0.34), colours[k % 10], (x + wide / 2, 0.22 + high / 2, 0.08), round=0.005, steps=1, turn=spin(z=-0.12) if k == 10 else None)
        chip((wide * 0.5, high * 0.45, 0.004), CREAM, (x + wide / 2, 0.24 + high / 2, 0.252)) if k != 10 else None
        x += wide
    with place((0, 0.208, 0.12)):
        box((0.5, 0.1, 0.36), '#d8cfdf', (0, 0.06, 0), round=0.022)
        box((0.5, 0.03, 0.36), '#8b7fa0', (0, 0.025, 0), round=0.01)
        box((0.24, 0.02, 0.06), '#5a5168', (0, 0.112, -0.03), round=0.006)
        cartridge((0, 0.19, -0.03), RED)
        for x, colour in ((-0.17, '#8b7fa0'), (0.17, '#8b7fa0')):
            box((0.07, 0.016, 0.05), colour, (x, 0.114, 0.08), round=0.006, steps=2)
        ball(0.011, '#ff6a5a', (-0.2, 0.065, 0.18), sides=10, glow=1.0)
        for x in (-0.06, 0.06):
            box((0.07, 0.034, 0.012), INK, (x, 0.055, 0.18), round=0.008, steps=2)


def controller(at, way, body, wire):
    lay = Matrix.Translation(at) @ spin(y=way)
    to = lay @ Vector((0, 0.02, -0.13))
    pipe([*wire, tuple(to)], 0.0125, INK, around=2)
    with place(at, spin(y=way)):
        box((0.5, 0.09, 0.25), body, round=0.042, steps=5, rough=0.45)
        for x in (-0.2, 0.2):
            blob([((x, -0.002, 0.05), 0.105, (1, 0.55, 1.15))], body, fine=0.018, soft=2, rough=0.45)
        box((0.12, 0.026, 0.04), INK, (-0.16, 0.053, -0.005), round=0.008)
        box((0.04, 0.026, 0.12), INK, (-0.16, 0.053, -0.005), round=0.008)
        for x, z, colour in ((0.11, 0.0, RED), (0.21, 0.0, TEAL), (0.16, -0.05, GOLD), (0.16, 0.05, LEAF)):
            rod(0.024, 0.028, colour, (x, 0.053, z), round=0.008, sides=18, rough=0.3)
        for x in (-0.03, 0.03):
            box((0.04, 0.016, 0.016), '#8b7fa0', (x, 0.048, 0.02), round=0.006, turn=spin(y=0.5), steps=2)


# Small, and it doesn't frighten anybody.
def ghost():
    def drape(u, v):
        way = u * math.tau
        if v < 0.5:
            up = v / 0.5 * math.pi / 2
            return (math.cos(way) * 0.17 * math.sin(up), 0.24 + 0.17 * math.cos(up), math.sin(way) * 0.16 * math.sin(up))
        low = (v - 0.5) * 2
        out = 0.17 + 0.035 * low + 0.02 * low * math.sin(way * 7)
        return (math.cos(way) * out, 0.24 - low * 0.235 + 0.02 * low * math.cos(way * 7), math.sin(way) * out * 0.95)
    sheet(drape, 56, 20, '#fbf7f2', thick=0.012, rough=0.9)
    for x in (-1, 1):
        ball(0.02, INK, (x * 0.06, 0.29, 0.152), squash=1.4, sides=12, rough=0.2)
        ball(0.006, '#ffffff', (x * 0.06 + 0.006, 0.302, 0.17), sides=6)
        rod(0.02, 0.006, '#f6b6b0', (x * 0.1, 0.245, 0.138), turn=spin(y=x * 0.6) @ FACING, round=0, sides=12)
        blob([((x * 0.185, 0.2, 0.05), 0.04, (1.1, 0.8, 0.9))], '#fbf7f2', fine=0.012, soft=2, rough=0.9)
    pipe([(-0.022, 0.25, 0.166), (0, 0.24, 0.17), (0.022, 0.25, 0.166)], 0.006, INK, steps=4, around=1)
    # Its cap, back to front.
    lathe([(0.145, 0.33), (0.13, 0.39), (0.08, 0.435), (0.003, 0.447)], TEAL, sides=32, angle=180, rough=0.9)
    slab([(math.cos(-k / 12 * math.pi) * 0.11, -math.sin(k / 12 * math.pi) * 0.12) for k in range(13)], 0.014, '#24505a', (0, 0.335, -0.1), round=0.004)
    ball(0.016, '#24505a', (0, 0.45, 0), sides=10)


def build():
    tile(PLUM_DARK, PLUM)
    planks(['#7c5492', '#75508a', '#83599a'], '#5d3f70', rows=7)
    rug()
    with place((0.05, 0, -0.98)):
        cupboard()
    with place((0.05, 1.177, -0.97)):
        television()
    controller((0.4, 0.13, 0.66), 0.45, CREAM, [(0.11, 0.29, -0.66), (0.14, 0.08, -0.35), (0.55, 0.07, -0.1), (0.75, 0.075, 0.2)])
    controller((-0.16, 0.13, 0.42), -0.35, '#8fd0b4', [(-0.01, 0.29, -0.66), (-0.05, 0.08, -0.4), (-0.3, 0.07, -0.2), (-0.2, 0.075, 0.1)])
    # A seat filled with beans, somebody on it, and a bowl.
    with place((-0.86, 0.05, 0.66), spin(y=0.75)):
        blob([((0, 0.17, 0), 0.36, (1.05, 0.5, 1.0)), ((0, 0.3, -0.16), 0.25, (1.15, 0.85, 0.75))], RED, fine=0.028, soft=10, rough=0.95)
        with place((0.0, 0.3, 0.07)):
            ghost()
    with place((1.0, 0.055, 0.98)):
        lathe([(0.09, 0), (0.1, 0.015), (0.17, 0.09), (0.18, 0.12), (0.165, 0.12), (0.13, 0.07), (0.003, 0.05)], TEAL, sides=40, angle=180, rough=0.35)
        for k in range(26):
            far = 0.027 * math.sqrt(k)
            for bit in range(3):
                ball(0.024, '#fff3cf' if (k + bit) % 4 else '#f6d98a', (math.cos(k * 2.4) * far + math.cos(bit * 2.1 + k) * 0.014, 0.155 - k * 0.0018 + 0.01 * (bit == 0), math.sin(k * 2.4) * far + math.sin(bit * 2.1 + k) * 0.014), sides=8)
    for x, z in ((0.74, 1.17), (1.24, 0.76)):
        ball(0.026, '#fff3cf', (x, 0.062, z), sides=8)
    # Something to drink, and games that are still out.
    with place((1.18, 0.05, 0.5), spin(y=0.6)):
        lathe([(0.055, 0), (0.065, 0.015), (0.065, 0.2), (0.052, 0.222), (0.052, 0.228), (0.046, 0.222)], '#e58f5a', sides=28, rough=0.28)
        pipe([(math.cos(k / 14 * math.tau) * 0.052, 0.225, math.sin(k / 14 * math.tau) * 0.052) for k in range(14)], 0.005, METAL, 0.28, steps=2, around=1, ring=True)
        chip((0.075, 0.05, 0.006), CREAM, (0, 0.12, 0.064))
        pipe([(0.01, 0.18, 0), (0.0, 0.32, 0.0), (0.04, 0.35, 0.02)], 0.008, CREAM, around=1)
    cartridge((0.86, 0.075, 0.28), TEAL, spin(y=0.9) @ spin(x=-math.pi / 2))
    cartridge((0.72, 0.075, 0.42), GOLD, spin(y=0.2) @ spin(x=-math.pi / 2))
    # On the cupboard, beside the television.
    plant((1.0, 0.66, -0.94), 0.5, GOLD)
    with place((-0.93, 0.66, -0.86), spin(y=0.5)):
        for k, colour in enumerate(('#5a8fb0', '#e58f5a', PLUM_DARK)):
            box((0.26, 0.045, 0.2), colour, (0, 0.024 + k * 0.047, 0), round=0.006, steps=1, turn=spin(y=(0.1, -0.15, 0.2)[k]))
    bulbs([(-1.02, 0.615, -0.604), (-0.36, 0.615, -0.604), (0.36, 0.615, -0.604), (1.12, 0.615, -0.604)], ['#ffd98a', '#f0a0c0', '#9fe0d0'], sag=0.05, each=0.12, r=0.017)
