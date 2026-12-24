# The calendar: today's date on a sheet that hangs from a coil. live.js draws the month.

from shapes import *


# Under this, `height` is where the land begins.
def hills(height, colour, z, low=0.475, wide=0.68):
    line = [(-wide + k * wide / 14, height(-wide + k * wide / 14)) for k in range(29)]
    points = [(x, max(low, y), z) for x, y in line] + [(x, low, z) for x, _ in line]
    shape('hills', points, [(k + 29, k + 30, k + 1, k) for k in range(28)], colour, angle=180).modifiers.new('thick', 'SOLIDIFY').thickness = 0.01


def tree(x, y, size, z, colour):
    chip((0.012 * size, 0.06 * size, 0.006), '#6b4a3a', (x, y, z))
    for k in range(3):
        w, h = (0.09 - k * 0.022) * size, 0.07 * size
        base = y + (0.02 + k * 0.042) * size
        shape('tree', [(x - w / 2, base, z + 0.004), (x + w / 2, base, z + 0.004), (x, base + h, z + 0.004)], [(0, 1, 2)], colour, angle=180)


def build():
    box((1.42, 2.08, 0.035), '#d9b98a', (0, 0, -0.018), round=0.008)
    for k in range(5):
        chip((1.36 - k * 0.004, 1.47 + k * 0.004, 0.006), '#fbf4e6' if k % 2 == 0 else '#e6d8bd', (0.004 * (4 - k), -0.27, 0.004 + k * 0.0055))
    # Over it a picture: evening on a lake in the snow, with a light on in the house.
    box((1.36, 0.56, 0.03), '#2d4f78', (0, 0.73, 0.006), round=0.006)
    with printed():
        for k, (colour, low, high) in enumerate((('#3d6690', 0.62, 0.86), ('#6d86a8', 0.56, 0.74), ('#d99a86', 0.5, 0.65))):
            chip((1.35, high - low, 0.004), colour, (0, (low + high) / 2, 0.0215 + k * 0.001))
        for k in range(26):
            ball(0.005 + 0.004 * (k % 4 == 0), '#fff6dc', (random.uniform(-0.64, 0.64), random.uniform(0.78, 0.985), 0.0235), sides=6, squash=1, glow=0.5)
        rod(0.062, 0.005, '#fff3cf', (0.38, 0.87, 0.025), turn=FACING, round=0, sides=28, glow=0.4)
        rod(0.054, 0.006, '#2d4f78', (0.405, 0.885, 0.0255), turn=FACING, round=0, sides=28)
    hills(lambda x: 0.6 + 0.17 * math.exp(-((x + 0.3) / 0.2) ** 2) + 0.12 * math.exp(-((x - 0.16) / 0.17) ** 2) + 0.14 * math.exp(-((x - 0.55) / 0.2) ** 2), '#8ea6c4', 0.031)
    hills(lambda x: 0.7 + 0.075 * math.exp(-((x + 0.3) / 0.075) ** 2) if abs(x + 0.3) < 0.1 else 0.0, '#f4f7fb', 0.034)
    hills(lambda x: 0.57 + 0.035 * math.sin(x * 5 + 1), '#dfe9f2', 0.038)
    hills(lambda x: 0.515 + 0.02 * math.sin(x * 7), '#f8fbff', 0.045)
    for x, size, colour in ((-0.56, 1.25, '#3f7466'), (-0.45, 0.95, '#4a8a78'), (-0.34, 1.1, '#3f7466'), (0.5, 1.2, '#3f7466'), (0.6, 0.95, '#4a8a78'), (-0.12, 0.75, '#4a8a78')):
        tree(x, 0.555, size, 0.042, colour)
    with place((0.2, 0.575, 0.048)):
        chip((0.15, 0.08, 0.008), '#8a4a34', (0, 0, 0))
        shape('roof', [(-0.1, 0.035, 0.006), (0.1, 0.035, 0.006), (0.055, 0.1, 0.006), (-0.055, 0.1, 0.006)], [(0, 1, 2, 3)], '#f8fbff', angle=180)
        chip((0.03, 0.035, 0.01), '#ffd98a', (-0.03, 0.0, 0.002), glow=1.0)
        chip((0.03, 0.055, 0.01), '#5b3426', (0.035, -0.012, 0.002))
    # The coil it hangs in, and the stick over that.
    for k in range(27):
        x = -0.65 + k * 0.05
        pipe([(x, 1.005 + math.cos(j / 8 * math.tau) * 0.034, math.sin(j / 8 * math.tau) * 0.034) for j in range(8)], 0.0065, METAL, 0.33, steps=2, around=1, ring=True)
    rod(0.038, 1.62, WOOD, (0, 1.075, 0.01), turn=spin(z=math.pi / 2), round=0.015, sides=28)
    for x in (-1, 1):
        ball(0.055, WOOD_DARK, (x * 0.83, 1.075, 0.01), sides=18)
        pipe([(x * 0.79 + math.cos(k / 8 * math.tau) * 0.0, 1.075 + math.cos(k / 8 * math.tau) * 0.043, 0.01 + math.sin(k / 8 * math.tau) * 0.043) for k in range(8)], 0.011, CREAM, 0.9, steps=2, around=1, ring=True)
    pipe([(-0.79, 1.11, 0.01), (-0.4, 1.27, -0.01), (0, 1.38, -0.02), (0.4, 1.27, -0.01), (0.79, 1.11, 0.01)], 0.0105, CREAM, 0.9)
    ball(0.032, GOLD, (0, 1.385, -0.01), sides=16, rough=0.33)
    # A pen on a string, tassels, and a corner that curls.
    pipe([(0.79, 1.04, 0.05), (0.83, 0.7, 0.05), (0.77, 0.3, 0.05), (0.79, 0.12, 0.05)], 0.0055, RED, 0.9, around=1)
    with place((0.79, 0.0, 0.05), spin(z=0.05)):
        rod(0.021, 0.2, TEAL, (0, 0.02, 0), sides=16, round=0.005, rough=0.4)
        lathe([(0.004, -0.13), (0.02, -0.08)], GOLD, sides=16, rough=0.33)
    for x in (-0.79,):
        ball(0.028, GOLD, (x, 1.015, 0.03), sides=12)
        for k in range(7):
            way = k / 7 * math.tau
            pipe([(x + math.cos(way) * 0.01, 1.0, 0.03 + math.sin(way) * 0.01), (x + math.cos(way) * 0.026, 0.835, 0.03 + math.sin(way) * 0.026)], 0.0065, '#d9583f', 0.9, steps=1, around=0)
    # Stuck beside it: a reminder, with a leaf on it.
    with place((-0.72, -0.78, 0.0345), spin(z=0.14)):
        box((0.3, 0.3, 0.008), '#f6d873', round=0.002, steps=1)
        with printed():
            for k in range(3):
                chip((0.18 - k * 0.04, 0.011, 0.004), '#8a6a2c', (-0.02, 0.05 - k * 0.05, 0.006))
        rod(0.022, 0.03, RED, (0, 0.12, 0.015), turn=FACING, sides=18, round=0.008, rough=0.35)


def page():
    w, h = 0.65, 0.71
    made = shape('page', [(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [(0, 1, 2, 3)], '#ffffff', rough=0.9)
    around = made.data.uv_layers.new(name='UVMap')
    for corner, uv in enumerate(((0, 0), (1, 0), (1, 1), (0, 1))):
        around.data[corner].uv = uv


LIVE = [('page', (0, -0.27, 0.031), page)]
