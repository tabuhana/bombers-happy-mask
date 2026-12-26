// Reads the models Blender made, as far as those go, and works out what of them the mouse can touch.

const KINDS = { 5120: Int8Array, 5121: Uint8Array, 5122: Int16Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array };
const WIDTH = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };
// What the mouse feels is made of blocks this big, which is quick to search however fine the model is.
const BLOCK = 0.13;

async function fetched(file) {
  const answer = await fetch(file);
  if (!answer.ok) throw new Error(`${file}: ${answer.status}`);
  return answer;
}

export async function readLook(look) {
  return (await fetched(`../looks/${look}/look.json`)).json();
}

/** `feels`: the mouse can touch it, so what it is made of is worked out as well. */
export async function readModel(file, feels = true) {
  const bytes = await (await fetched(file)).arrayBuffer(), sizes = new DataView(bytes);
  // A header of 12, then what is in it, then the numbers, each behind its length and its kind.
  const long = sizes.getUint32(12, true), numbers = 20 + long + 8;
  const about = JSON.parse(new TextDecoder().decode(new Uint8Array(bytes, 20, long)));

  const read = (nth) => {
    const { bufferView, byteOffset = 0, componentType, count, type, normalized = false } = about.accessors[nth], view = about.bufferViews[bufferView];
    const Kind = KINDS[componentType], start = numbers + (view.byteOffset ?? 0) + byteOffset;
    // Some leave room after each, so the next begins at a round number.
    const wide = view.byteStride ? view.byteStride / Kind.BYTES_PER_ELEMENT : WIDTH[type];
    return new THREE.BufferAttribute(new Kind(bytes.slice(start, start + count * wide * Kind.BYTES_PER_ELEMENT)), wide, normalized);
  };

  const paints = about.materials.map(({ name, pbrMetallicRoughness: { baseColorFactor = [1, 1, 1], roughnessFactor = 1 }, emissiveFactor = [0, 0, 0], alphaMode }) => {
    const paint = new THREE.MeshStandardMaterial({ name, roughness: roughnessFactor, vertexColors: true });
    paint.color.setRGB(...baseColorFactor.slice(0, 3));
    paint.emissive.setRGB(...emissiveFactor);
    // Glass.
    if (alphaMode === 'BLEND') Object.assign(paint, { transparent: true, opacity: baseColorFactor[3], depthWrite: false });
    return paint;
  });

  const make = (nth) => {
    const { name = '', mesh, children = [], translation, rotation, scale } = about.nodes[nth], made = new THREE.Group();
    made.name = name;
    if (translation) made.position.fromArray(translation);
    if (rotation) made.quaternion.fromArray(rotation);
    if (scale) made.scale.fromArray(scale);
    for (const { attributes, indices, material } of mesh === undefined ? [] : about.meshes[mesh].primitives) {
      const shape = new THREE.BufferGeometry();
      shape.setAttribute('position', read(attributes.POSITION));
      shape.setAttribute('normal', read(attributes.NORMAL));
      shape.setAttribute('color', read(attributes.COLOR_0));
      if (attributes.TEXCOORD_0 !== undefined) shape.setAttribute('uv', read(attributes.TEXCOORD_0));
      shape.setIndex(read(indices));
      const part = new THREE.Mesh(shape, paints[material]);
      part.castShadow = !paints[material].transparent;
      part.receiveShadow = true;
      // Glass comes after whatever is behind it.
      if (paints[material].transparent) part.renderOrder = 3;
      made.add(part);
    }
    for (const child of children) made.add(make(child));
    return made;
  };
  const made = make(about.scenes[about.scene ?? 0].nodes[0]);
  return { made, paints, body: feels ? blocks(made) : null };
}

export const meshOf = (part) => {
  let found = null;
  part?.traverse((one) => { if (one.isMesh) found ??= one; });
  return found;
};

function blocks(made) {
  made.updateMatrixWorld(true);
  const box = new THREE.Box3().setFromObject(made), size = box.getSize(new THREE.Vector3());
  const [wide, high, deep] = [size.x, size.y, size.z].map((long) => Math.floor(long / BLOCK) + 1);
  const full = new Uint8Array(wide * high * deep), dot = new THREE.Vector3();
  made.traverse((mesh) => {
    if (!mesh.isMesh) return;
    const { position } = mesh.geometry.attributes, corners = mesh.geometry.index.array, at = new Float32Array(position.count * 3);
    for (let k = 0; k < position.count; k++) dot.fromBufferAttribute(position, k).applyMatrix4(mesh.matrixWorld).sub(box.min).divideScalar(BLOCK).toArray(at, k * 3);
    for (let k = 0; k < corners.length; k += 3) {
      const [a, b, c] = [corners[k] * 3, corners[k + 1] * 3, corners[k + 2] * 3];
      const [ux, uy, uz, vx, vy, vz] = [at[b] - at[a], at[b + 1] - at[a + 1], at[b + 2] - at[a + 2], at[c] - at[a], at[c + 1] - at[a + 1], at[c + 2] - at[a + 2]];
      // Close enough together that no block is skipped.
      const many = Math.ceil(Math.max(Math.abs(ux), Math.abs(uy), Math.abs(uz), Math.abs(vx), Math.abs(vy), Math.abs(vz)) * 1.5) || 1;
      for (let i = 0; i <= many; i++) for (let j = 0; i + j <= many; j++) {
        const [s, t] = [i / many, j / many];
        full[(at[a] + ux * s + vx * t | 0) + wide * ((at[a + 1] + uy * s + vy * t | 0) + high * (at[a + 2] + uz * s + vz * t | 0))] = 1;
      }
    }
  });
  return { box, wide, high, deep, full };
}

const own = new THREE.Ray(), back = new THREE.Matrix4(), meets = new THREE.Vector3();

// How far along the ray it meets the part, or nothing.
export function touches(ray, stands, { box, wide, high, deep, full }) {
  own.copy(ray).applyMatrix4(back.copy(stands).invert());
  if (!own.intersectBox(box, meets)) return null;
  const step = BLOCK * 0.45;
  meets.addScaledVector(own.direction, step * 0.01);
  for (;;) {
    const [x, y, z] = [Math.floor((meets.x - box.min.x) / BLOCK), Math.floor((meets.y - box.min.y) / BLOCK), Math.floor((meets.z - box.min.z) / BLOCK)];
    if (x < 0 || y < 0 || z < 0 || x >= wide || y >= high || z >= deep) return null;
    if (full[x + wide * (y + high * z)]) return meets.applyMatrix4(stands).distanceTo(ray.origin);
    meets.addScaledVector(own.direction, step);
  }
}
