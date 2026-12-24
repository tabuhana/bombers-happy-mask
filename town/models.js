// Reads the models Blender made: shapes, their plain colours and names, which is all that is in them.

const KINDS = { 5121: Uint8Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array };
const WIDTH = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };

// The part's name to the part.
export async function readModels(file) {
  const answer = await fetch(file);
  if (!answer.ok) throw new Error(`${file}: ${answer.status}`);
  const bytes = await answer.arrayBuffer(), sizes = new DataView(bytes);
  // A header of 12, then what is in it, then the numbers, each behind its length and its kind.
  const long = sizes.getUint32(12, true), numbers = 20 + long + 8;
  const about = JSON.parse(new TextDecoder().decode(new Uint8Array(bytes, 20, long)));

  const read = (nth) => {
    const { bufferView, byteOffset = 0, componentType, count, type, normalized = false } = about.accessors[nth], view = about.bufferViews[bufferView];
    if (view.byteStride) throw new Error(`${file} mixes its numbers`);
    const start = numbers + (view.byteOffset ?? 0) + byteOffset, wide = WIDTH[type];
    return new THREE.BufferAttribute(new KINDS[componentType](bytes.slice(start, start + count * wide * KINDS[componentType].BYTES_PER_ELEMENT)), wide, normalized);
  };

  const paints = about.materials.map(({ pbrMetallicRoughness: { baseColorFactor = [1, 1, 1], roughnessFactor = 1 }, emissiveFactor = [0, 0, 0] }) => {
    const paint = new THREE.MeshStandardMaterial({ roughness: roughnessFactor });
    paint.color.setRGB(...baseColorFactor.slice(0, 3));
    paint.emissive.setRGB(...emissiveFactor);
    return paint;
  });
  const shaded = paints.map((paint) => Object.assign(paint.clone(), { vertexColors: true }));

  const make = (nth) => {
    const { name, mesh, children = [], translation, rotation, scale } = about.nodes[nth], made = new THREE.Group();
    made.name = name;
    if (translation) made.position.fromArray(translation);
    if (rotation) made.quaternion.fromArray(rotation);
    if (scale) made.scale.fromArray(scale);
    for (const { attributes, indices, material } of mesh === undefined ? [] : about.meshes[mesh].primitives) {
      const shape = new THREE.BufferGeometry();
      shape.setAttribute('position', read(attributes.POSITION));
      shape.setAttribute('normal', read(attributes.NORMAL));
      if (attributes.TEXCOORD_0 !== undefined) shape.setAttribute('uv', read(attributes.TEXCOORD_0));
      if (attributes.COLOR_0 !== undefined) shape.setAttribute('color', read(attributes.COLOR_0));
      shape.setIndex(read(indices));
      made.add(new THREE.Mesh(shape, (attributes.COLOR_0 === undefined ? paints : shaded)[material]));
    }
    made.add(...children.map(make));
    return made;
  };
  return Object.fromEntries(about.scenes[about.scene ?? 0].nodes.map(make).map((part) => [part.name, part]));
}
