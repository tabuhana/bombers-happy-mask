// Lines that are as thick on the screen wherever they are, near or far.

// The page, in its own pixels.
export const thickness = { size: { value: new THREE.Vector2(1, 1) } };

export const THIN = `
  uniform vec2 size;
  // Where that point is on the screen, moved aside by half of so many pixels. The other point says which way the line goes.
  vec4 thin(vec3 here, vec3 there, float side, float wide) {
    vec4 at = projectionMatrix * viewMatrix * vec4(here, 1.0), next = projectionMatrix * viewMatrix * vec4(there, 1.0);
    vec2 way = normalize((next.xy / next.w - at.xy / at.w) * size + vec2(1e-6, 0.0));
    at.xy += vec2(-way.y, way.x) * side * wide / size * at.w;
    return at;
  }
`;

export const COLOURED = `
  uniform vec3 colour;
  varying float shows;
  void main() {
    gl_FragColor = vec4(colour, shows);
    #include <colorspace_fragment>
  }
`;

// Two triangles between each pair of points and the next.
export function ribbon(many, closes = false) {
  const corners = [];
  for (let k = 0; k < many - (closes ? 0 : 1); k++) {
    const [a, b] = [k * 2, (k + 1) % many * 2];
    corners.push(a, a + 1, b, b, a + 1, b + 1);
  }
  return corners;
}

export function shapeOf(attributes, corners) {
  const shape = new THREE.BufferGeometry();
  for (const [name, wide, numbers] of attributes) shape.setAttribute(name, new THREE.BufferAttribute(new Float32Array(numbers), wide));
  shape.setIndex(corners);
  return shape;
}
