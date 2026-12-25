# Makes a model small and quick to draw: colours go into its corners, so all that shines alike is drawn at once, and numbers get
# no more room than they need. What comes out is still an ordinary .glb, with KHR_mesh_quantization.

import json
import struct

import numpy as np

KINDS = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def read(about, numbers, nth):
    one = about['accessors'][nth]
    view = about['bufferViews'][one['bufferView']]
    start, wide = view.get('byteOffset', 0) + one.get('byteOffset', 0), WIDE[one['type']]
    found = np.frombuffer(numbers, KINDS[one['componentType']], one['count'] * wide, start).reshape(-1, wide)
    if one.get('normalized'):
        return found.astype(np.float32) / np.iinfo(found.dtype).max
    return found


# How rough things are, in a few steps.
def shines(rough):
    return next(step for upto, step in ((0.25, 0.18), (0.5, 0.33), (0.8, 0.68), (2, 0.92)) if rough < upto)


class Packed:
    def __init__(self):
        self.bytes, self.views, self.accessors = bytearray(), [], []

    def add(self, values, kind, shape, room=0, **more):
        while len(self.bytes) % 4:
            self.bytes.append(0)
        view = {'buffer': 0, 'byteOffset': len(self.bytes), 'byteLength': values.nbytes, 'target': 34963 if shape == 'SCALAR' else 34962}
        if room:
            view['byteStride'] = room
        self.views.append(view)
        self.bytes += values.tobytes()
        self.accessors.append({'bufferView': len(self.views) - 1, 'componentType': kind, 'count': len(values), 'type': shape, **more})
        return len(self.accessors) - 1


def squeeze(file):
    raw = open(file, 'rb').read()
    long = struct.unpack_from('<I', raw, 12)[0]
    about, numbers = json.loads(raw[20:20 + long]), raw[28 + long:]
    packed, paints, meshes = Packed(), [], []

    def paint(of):
        if of not in paints:
            paints.append(of)
        return paints.index(of)

    for node in list(about['nodes']):
        if 'mesh' not in node:
            continue
        alike = {}
        for part in about['meshes'][node['mesh']]['primitives']:
            made = about['materials'][part['material']]
            plain = made['pbrMetallicRoughness']
            colour = np.array(plain.get('baseColorFactor', [1, 1, 1, 1]), np.float32)
            has = part['attributes']
            points = read(about, numbers, has['POSITION'])
            shade = read(about, numbers, has['COLOR_0'])[:, :3] if 'COLOR_0' in has else np.ones((len(points), 3), np.float32)
            glow = tuple(round(one, 4) for one in made.get('emissiveFactor', [0, 0, 0]))
            key = (shines(plain.get('roughnessFactor', 1)), glow, round(float(colour[3]), 3), made['name'].startswith('lamp') and any(glow))
            around = read(about, numbers, has['TEXCOORD_0']) if 'TEXCOORD_0' in has else None
            alike.setdefault((*key, around is not None), []).append((points, read(about, numbers, has['NORMAL']), shade * colour[:3], read(about, numbers, part['indices']).ravel(), around))
        every = np.concatenate([one[0] for many in alike.values() for one in many])
        # As much every way, or surfaces would face elsewhere once it is made large again.
        least, size = every.min(0), np.full(3, max(np.ptp(every, 0).max(), 1e-6))
        parts = []
        for (rough, glow, clear, lamp, _), many in alike.items():
            points, normals, colours = (np.concatenate([one[k] for one in many]) for k in range(3))
            starts = np.cumsum([0] + [len(one[0]) for one in many])
            corners = np.concatenate([one[3].astype(np.uint32) + start for one, start in zip(many, starts)])
            spots = np.zeros((len(points), 4), np.uint16)
            spots[:, :3] = np.round((points - least) / size * 65535)
            ways = np.zeros((len(points), 4), np.int8)
            ways[:, :3] = np.round(normals * 127)
            inks = np.full((len(points), 4), 65535, np.uint16)
            inks[:, :3] = np.round(np.clip(colours, 0, 1) * 65535)
            # As they are stored, which is what glTF asks for.
            low, high = spots[:, :3].min(0).tolist(), spots[:, :3].max(0).tolist()
            has = {
                'POSITION': packed.add(spots, 5123, 'VEC3', 8, normalized=True, min=low, max=high),
                'NORMAL': packed.add(ways, 5120, 'VEC3', 4, normalized=True),
                'COLOR_0': packed.add(inks, 5123, 'VEC4', normalized=True),
            }
            if many[0][4] is not None:
                has['TEXCOORD_0'] = packed.add(np.concatenate([one[4] for one in many]), 5126, 'VEC2')
            small = len(points) < 65536
            parts.append({
                'attributes': has,
                'indices': packed.add(corners.astype(np.uint16 if small else np.uint32), 5123 if small else 5125, 'SCALAR'),
                'material': paint((rough, glow, clear, lamp)),
            })
        meshes.append({'primitives': parts})
        about['nodes'].append({'mesh': len(meshes) - 1, 'translation': least.tolist(), 'scale': size.tolist()})
        del node['mesh']
        node.setdefault('children', []).append(len(about['nodes']) - 1)

    def material(rough, glow, clear, lamp):
        made = {'name': 'lamp' if lamp else 'paint', 'pbrMetallicRoughness': {'metallicFactor': 0, 'roughnessFactor': rough, 'baseColorFactor': [1, 1, 1, clear]}}
        return made | ({'emissiveFactor': glow} if any(glow) else {}) | ({'alphaMode': 'BLEND'} if clear < 1 else {})

    while len(packed.bytes) % 4:
        packed.bytes.append(0)
    wanted = {
        'asset': {'version': '2.0', 'generator': 'Happy Mask'},
        'extensionsUsed': ['KHR_mesh_quantization'], 'extensionsRequired': ['KHR_mesh_quantization'],
        'scene': 0, 'scenes': about['scenes'], 'nodes': about['nodes'], 'meshes': meshes, 'materials': [material(*one) for one in paints],
        'accessors': packed.accessors, 'bufferViews': packed.views, 'buffers': [{'byteLength': len(packed.bytes)}],
    }
    words = json.dumps(wanted, separators=(',', ':')).encode()
    words += b' ' * (-len(words) % 4)
    with open(file, 'wb') as out:
        out.write(struct.pack('<4sIIII', b'glTF', 2, 28 + len(words) + len(packed.bytes), len(words), 0x4E4F534A) + words)
        out.write(struct.pack('<II', len(packed.bytes), 0x004E4942) + packed.bytes)
    return len(paints)
