# Weather: a window with curtains and flowers on its sill. live.js draws the sky that is behind it.

from shapes import *

WHITE, SHADE = '#fbf4e6', '#efe5d2'
W, H = 1.12, 1.36


def frame():
    for x in (-1, 1):
        box((0.13, H + 0.26, 0.2), WHITE, (x * (W / 2 + 0.065), 0, 0), round=0.022)
    box((W + 0.44, 0.16, 0.24), WHITE, (0, H / 2 + 0.09, 0.01), round=0.025)
    box((W + 0.56, 0.06, 0.3), WHITE, (0, H / 2 + 0.19, 0.02), round=0.02)
    box((W + 0.5, 0.09, 0.42), WHITE, (0, -H / 2 - 0.045, 0.09), round=0.03, steps=4)
    box((W + 0.26, 0.12, 0.16), SHADE, (0, -H / 2 - 0.14, 0.0), round=0.02)
    # The two halves that open, each with a bar across.
    for x in (-1, 1):
        with place((x * W / 4, 0, 0.03)):
            for side in (-1, 1):
                box((0.06, H, 0.07), SHADE, (side * (W / 4 - 0.03), 0, 0), round=0.012, steps=2)
                box((W / 2, 0.06, 0.07), SHADE, (0, side * (H / 2 - 0.03), 0), round=0.012, steps=2)
            box((W / 2 - 0.1, 0.04, 0.05), SHADE, (0, 0.16, 0), round=0.01, steps=2)
    for x in (-1, 1):
        ball(0.022, GOLD, (x * 0.045, -0.1, 0.085), sides=14, rough=0.3)
    pipe([(0.045, -0.1, 0.1), (0.05, -0.15, 0.115), (0.05, -0.19, 0.11)], 0.011, GOLD, 0.3, around=2)


# One curtain, drawn aside: wide at the top, held in by a band, falling loose under it.
def curtain(side):
    top, tied, low = 0.8, -0.18, -0.74

    def fall(u, v):
        y = top + (low - top) * v
        near = (top - y) / (top - tied) if y > tied else 1 - (tied - y) / (tied - low)
        near = near ** 1.7 if y > tied else near ** 0.8
        wide = 0.52 * (1 - near) + 0.13 * near + (0.0 if y > tied else -0.18 * (1 - near))
        fold = math.sin(u * math.tau * 4.5)
        return (side * (0.8 - u * wide), y - (0.02 * math.cos(u * 9) if v == 1 else 0), 0.19 + fold * (0.032 - 0.012 * near) + 0.03 * near)

    stripes = {0: '#e0745c', 1: '#e0745c', 2: '#f6d9b8'}
    sheet(fall, 54, 34, lambda i, k: '#fbeeda' if k in (32, 31) else '#e0745c' if i // 3 % 3 else '#ef9a7e', thick=0.012, rough=0.95)
    with place((side * 0.735, tied, 0.225)):
        pipe([(math.cos(k / 12 * math.tau) * 0.088, side * math.cos(k / 12 * math.tau) * 0.03, math.sin(k / 12 * math.tau) * 0.062) for k in range(12)], 0.019, GOLD, 0.8, steps=3, around=2, ring=True)
        # Its tassel.
        ball(0.026, GOLD, (-side * 0.05, -0.05, 0.07), sides=12)
        lathe([(0.014, -0.06), (0.032, -0.15)], '#d99f3c', (-side * 0.05, 0, 0.07), sides=12)


def rail():
    pipe([(-0.94, 0.84, 0.2), (0.94, 0.84, 0.2)], 0.024, WOOD, sharp=True, around=4)
    for x in (-1, 1):
        ball(0.05, WOOD_DARK, (x * 0.96, 0.84, 0.2), sides=20)
        pipe([(x * 0.86, 0.84, 0.2), (x * 0.86, 0.84, 0.02)], 0.018, WOOD_DARK, sharp=True)
        for k in range(8):
            with place((x * (0.8 - k * 0.07), 0.835, 0.2)):
                pipe([(0, math.cos(j / 8 * math.tau) * 0.037, math.sin(j / 8 * math.tau) * 0.037) for j in range(8)], 0.007, GOLD, 0.35, steps=2, around=1, ring=True)


def geranium(at, colour, size):
    x, y, z = at
    pot('#c4633f', size * 0.62, at)
    for k in range(11):
        leaf((x, y + 0.16 * size, z), k * 2.4, 0.19 * size, 0.13 * size, 0.35 + (k % 4) * 0.22, LEAF if k % 3 else LEAF_DARK, rows=4, thick=0.009)
    for k in range(4):
        way = k * 1.7 + 0.7
        tip = (x + math.cos(way) * 0.085 * size, y + (0.36 + 0.05 * (k % 2)) * size, z + math.sin(way) * 0.06 * size + 0.02)
        pipe([(x, y + 0.16 * size, z), tip], 0.007, LEAF_DARK, around=1, steps=2)
        for j in range(8):
            out = 0.04 * math.sqrt(j) * size
            head = (tip[0] + math.cos(j * 2.4) * out, tip[1] + 0.02 - out * 0.4, tip[2] + math.sin(j * 2.4) * out)
            pipe([(tip[0], tip[1] - 0.05 * size, tip[2]), head], 0.0045, LEAF_DARK, around=0, steps=1, sharp=True)
            flower(head, 0.045 * size, colour if j % 3 else mix(colour, '#ffffff', 0.3), petals=5, turn=spin(x=0.75 + 0.5 * math.sin(j * 2.4), z=-0.6 * math.cos(j * 2.4)))


def build():
    frame()
    rail()
    curtain(-1)
    curtain(1)
    sill = -H / 2
    geranium((-0.24, sill, 0.17), '#e2503f', 0.95)
    geranium((0.09, sill, 0.18), '#f3b13f', 0.85)
    # A small watering can.
    with place((0.38, sill, 0.18), spin(y=-0.4)):
        lathe([(0.085, 0), (0.09, 0.01), (0.075, 0.15), (0.068, 0.15), (0.066, 0.13)], TEAL, rough=0.35, sides=28, round=0.005)
        pipe([(0.07, 0.04, 0), (0.15, 0.1, 0), (0.2, 0.17, 0)], 0.014, TEAL, 0.35, around=2)
        lathe([(0.014, 0), (0.036, 0.035), (0.034, 0.042)], GOLD, (0.195, 0.165, 0), turn=spin(z=-0.75), sides=16, rough=0.35)
        pipe([(-0.075, 0.12, 0), (-0.14, 0.16, 0), (-0.13, 0.05, 0), (-0.085, 0.03, 0)], 0.011, TEAL, 0.35, around=2)


def sky():
    w, h = W / 2, H / 2
    made = shape('sky', [(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [(0, 1, 2, 3)], '#ffffff', rough=0.9)
    around = made.data.uv_layers.new(name='UVMap')
    for corner, uv in enumerate(((0, 0), (1, 0), (1, 1), (0, 1))):
        around.data[corner].uv = uv


LIVE = [('sky', (0, 0, -0.02), sky)]
