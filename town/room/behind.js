// What is behind the room: a forest, a city or a river round it, or a colour, or only the sky. It is softer than the room, melts into
// the sky before it ends, and what would stand between you and the room sinks into the ground.

import { eased, is_there, mix, smooth, step } from './eased.js';
import { pixels, seconds, sky as weather } from './weather.js';

const TAU = Math.PI * 2;
// Between the places on the floor, which is where it lies round, and how high its ground is.
const MIDDLE = 3.2;
export const GROUND = -1.73;
// Nothing stands nearer than this. From there on it melts away, until it is gone.
const CLEAR = 10.5, GONE = 31;

const vec = (x = 0, y = 0, z = 0) => ({ value: new THREE.Vector3(x, y, z) });
const all = {
  toward: { value: new THREE.Vector2() }, screen: { value: new THREE.Vector2(1, 1) }, seconds, comes: { value: 0 }, dark: { value: 0 },
  wind: { value: 0 }, white: { value: 0 }, wet: { value: 0 }, way: vec(0, 1, 0), sunny: vec(), high: vec(), low: vec(),
  sky: { value: [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()] },
};

// ---- how it is painted ----

const BOTH = `
  uniform vec3 way, sunny, high, low, sky[3];
  uniform vec2 screen;
  uniform float seconds, comes, dark, white, wet;
  // The page's own sky, right there on the screen.
  vec3 skyHere() {
    vec2 at = vec2(gl_FragCoord.x / screen.x, 1.0 - gl_FragCoord.y / screen.y);
    float out_ = length((at - vec2(0.5, 0.46)) / vec2(0.7071, 0.7637));
    return out_ < 0.52 ? mix(sky[0], sky[1], out_ / 0.52) : mix(sky[1], sky[2], min(1.0, (out_ - 0.52) / 0.48));
  }
  float hash(vec2 at) { return fract(sin(dot(at, vec2(41.3, 289.1))) * 43758.5453); }
  float noise(vec2 at) {
    vec2 cell = floor(at), in_ = fract(at);
    in_ *= in_ * (3.0 - 2.0 * in_);
    return mix(mix(hash(cell), hash(cell + vec2(1.0, 0.0)), in_.x), mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), in_.x), in_.y);
  }
  // Lit, and as far into the sky as it is away. What glows does so through some of the haze.
  vec4 seen(vec3 colour, vec3 faces, float far, vec3 glows) {
    float up = faces.y * 0.5 + 0.5;
    colour = mix(colour, vec3(0.86, 0.9, 0.96), white * smoothstep(0.35, 0.8, faces.y));
    colour *= 1.0 - wet * 0.18;
    vec3 lit = colour * (mix(low, high, up) + sunny * max(0.0, dot(faces, way)));
    float ends = mix(${CLEAR.toFixed(1)}, ${GONE.toFixed(1)}, comes), away = smoothstep(${(CLEAR - 6).toFixed(1)}, ends, far);
    if (away > 0.992) discard;
    vec3 shown = pow(lit, vec3(1.0 / 2.2));
    shown = mix(shown, skyHere(), 0.16 + 0.84 * away);
    return vec4(shown + glows * (1.0 - away * 0.9), 1.0);
  }
`;

const THING = `
  attribute vec4 tint;
  // Where it stands and how it is turned, how big it is, and what is its own: a colour, and a number.
  attribute vec4 stands, dye;
  attribute vec3 big;
  uniform vec2 toward;
  uniform float seconds, comes, wind, sways;
  varying vec4 tinted;
  varying vec3 faces, own;
  varying float far;
  flat varying float which;
  vec3 turned(vec3 at) {
    float c = cos(stands.w), s = sin(stands.w);
    return vec3(c * at.x + s * at.z, at.y, c * at.z - s * at.x);
  }
  void main() {
    vec2 out_ = stands.xz - ${MIDDLE.toFixed(1)};
    far = length(out_);
    // It sinks where it would be in the way.
    float front = dot(out_, toward), side = length(out_ - toward * front);
    float is = 1.0 - smoothstep(6.0, 11.0, front) * (1.0 - smoothstep(17.0, 27.0, side));
    is *= smoothstep(0.0, 1.0, comes * 2.2 - far / ${GONE.toFixed(1)} * 1.2);
    own = position * big;
    vec3 at = turned(own) * is;
    float gust = wind * (0.7 + 0.3 * sin(seconds * 0.9 + stands.x * 0.2));
    at.xz += vec2(0.92, 0.35) * sways * gust * own.y * own.y * 0.022 * (0.6 + sin(seconds * 2.1 + stands.x + stands.z * 1.7));
    faces = normalize(turned(normal / big));
    tinted = vec4(tint.rgb * dye.rgb, tint.a);
    which = dye.a;
    gl_Position = projectionMatrix * viewMatrix * vec4(at + stands.xyz, 1.0);
  }
`;

const PLAIN = `
  ${BOTH}
  varying vec4 tinted;
  varying vec3 faces, own;
  varying float far;
  flat varying float which;
  void main() {
    vec3 colour = tinted.rgb * mix(0.9, 1.08, which);
    gl_FragColor = seen(colour, normalize(faces), far, tinted.a * dark * vec3(0.95, 0.68, 0.32));
  }
`;

// Windows, a storey at a time. Some of them have a light on at night, always the same ones.
const HOUSE = `
  ${BOTH}
  varying vec4 tinted;
  varying vec3 faces, own;
  varying float far;
  flat varying float which;
  void main() {
    vec3 colour = tinted.rgb * mix(0.94, 1.05, which), glows = vec3(0.0);
    vec3 side = normalize(faces);
    if (side.y < 0.5 && tinted.a < 0.5) {
      vec3 flat_ = normalize(cross(dFdx(own), dFdy(own)));
      vec2 at = vec2(abs(flat_.x) > 0.5 ? own.z : own.x, own.y) / vec2(0.46, 0.58);
      vec2 cell = floor(at), in_ = fract(at);
      // Soft by as much as one dot of the screen covers, so far ones don't crackle.
      vec2 soft = fwidth(at) * 0.75, edges = smoothstep(vec2(0.24, 0.26) - soft, vec2(0.24, 0.26) + soft, in_) * smoothstep(vec2(0.76, 0.78) + soft, vec2(0.76, 0.78) - soft, in_);
      float is = edges.x * edges.y * step(1.0, at.y);
      float who = hash(cell + which * 91.0 + (abs(flat_.x) > 0.5 ? 17.0 : 0.0));
      float on = step(0.52, who) * smoothstep(who * 0.5, who * 0.5 + 0.25, dark);
      colour = mix(colour, mix(vec3(0.2, 0.3, 0.38), vec3(0.42, 0.55, 0.62), who), is * 0.75);
      glows = is * on * mix(vec3(0.6, 0.34, -0.06), vec3(0.5, 0.42, 0.12), fract(who * 7.0));
    }
    gl_FragColor = seen(colour, side, far, glows);
  }
`;

const LAND = `
  varying vec3 at;
  void main() {
    at = (modelMatrix * vec4(position, 1.0)).xyz;
    gl_Position = projectionMatrix * viewMatrix * vec4(at, 1.0);
  }
`;

const lands = {
  forest: `
    vec3 grass = mix(vec3(0.105, 0.2, 0.075), vec3(0.2, 0.29, 0.09), noise(q * 0.32) * 0.7 + noise(q * 1.7) * 0.3);
    // Darker under the trees.
    grass *= mix(1.12, 0.66, smoothstep(8.5, 15.0, far + noise(q * 0.5) * 4.0));
    // A path that winds out of the clearing.
    float path = abs(q.y - q.x * 0.35 - sin(q.x * 0.24) * 2.6 - 1.5);
    float walked = smoothstep(1.05, 0.7, path + noise(q * 2.4) * 0.35) * smoothstep(5.0, 8.0, far);
    colour = mix(grass, vec3(0.36, 0.25, 0.14), walked * 0.8);
    // The light of the fire.
    vec2 fire = q - vec2(4.6, -9.6);
    glows = vec3(0.55, 0.28, 0.08) * dark * exp(-dot(fire, fire) * 0.22);
  `,
  city: `
    vec2 cell = mod(q, 8.0) - 4.0, apart = abs(cell);
    float isSquare = step(max(abs(q.x), abs(q.y)), 10.8);
    float street = step(min(apart.x, apart.y), 1.15) * (1.0 - isSquare);
    // Paving, a walk along the street, and the street with its dashes.
    vec2 slab = abs(fract(q * 0.83) - 0.5);
    vec3 paving = mix(vec3(0.42, 0.37, 0.33), vec3(0.5, 0.45, 0.4), hash(floor(q * 0.83))) * (1.0 - 0.16 * step(0.47, max(slab.x, slab.y)));
    colour = mix(vec3(0.44, 0.41, 0.4), paving, isSquare);
    float dash = step(apart.x, 0.05) * step(0.5, fract(q.y * 0.5)) + step(apart.y, 0.05) * step(0.5, fract(q.x * 0.5));
    dash *= step(1.4, max(apart.x, apart.y));
    colour = mix(colour, mix(vec3(0.115, 0.12, 0.15), vec3(0.6, 0.56, 0.45), dash * 0.8), street);
    // A lawn in the square, round the room.
    float lawn = smoothstep(9.3, 9.2, max(abs(q.x), abs(q.y))) * smoothstep(7.4, 7.5, length(q));
    colour = mix(colour, vec3(0.15, 0.25, 0.1) * (0.85 + 0.3 * noise(q * 1.6)), lawn);
    // Light under every lamp. They stand where two streets meet.
    vec2 lamp = abs(apart - 1.45);
    glows = vec3(0.5, 0.31, 0.12) * dark * exp(-dot(lamp, lamp) * 0.55) * (1.0 - isSquare);
  `,
  river: `
    float across = q.x - q.y, along = -(q.x + q.y);
    float off = abs(along * 0.7071 - bed(across * 0.7071));
    vec3 grass = mix(vec3(0.15, 0.26, 0.085), vec3(0.25, 0.34, 0.11), noise(q * 0.28) * 0.7 + noise(q * 1.9) * 0.3);
    vec3 flowers = mix(vec3(0.75, 0.42, 0.42), vec3(0.78, 0.66, 0.3), step(0.5, hash(floor(q * 3.0) + 7.0)));
    grass = mix(grass, flowers, step(0.955, hash(floor(q * 3.0))) * step(length(fract(q * 3.0) - 0.5), 0.3) * step(7.5, far));
    vec3 sand = vec3(0.52, 0.42, 0.27) * (0.9 + 0.2 * noise(q * 3.0));
    float edge = off + noise(q * 0.9) * 0.5;
    colour = mix(sand, grass, smoothstep(3.1, 3.7, edge));
    // The water has the sky in it, and the light in strokes that go with the stream.
    float water = smoothstep(2.75, 2.6, edge);
    vec2 stream = vec2(across * 0.7071 * 0.45 - seconds * 0.5, along * 0.7071 * 2.1);
    float strokes = smoothstep(0.66, 0.8, noise(stream) * 0.65 + noise(stream * 2.3 + 5.0) * 0.35);
    vec3 deep = mix(pow(sky[0], vec3(2.2)) * 0.75, vec3(0.05, 0.16, 0.2), 0.35 + 0.35 * smoothstep(2.6, 0.4, edge));
    colour = mix(colour, deep, water);
    glows = vec3(0.16, 0.2, 0.2) * strokes * water * mix(1.0, 0.45, dark) + vec3(0.1) * water * smoothstep(2.3, 2.6, edge);
    // At night the stars are in it.
    vec2 star = fract(q * 1.9) - 0.5, whose = floor(q * 1.9);
    glows += vec3(0.75, 0.8, 0.95) * water * dark * step(0.9, hash(whose)) * smoothstep(0.09, 0.02, length(star + (vec2(hash(whose + 3.0), hash(whose + 9.0)) - 0.5) * 0.7));
  `,
};
// Where the river lies, seen from where the room is first looked at: behind it, from one side to the other.
const bed = (across) => 15 + Math.sin(across * 0.13 + 0.6) * 3.4 + Math.sin(across * 0.05) * 2.5;
const BED = 'float bed(float across) { return 15.0 + sin(across * 0.13 + 0.6) * 3.4 + sin(across * 0.05) * 2.5; }';

const landPaint = (name) => new THREE.ShaderMaterial({
  uniforms: all, vertexShader: LAND,
  fragmentShader: `${BOTH} ${BED}
    varying vec3 at;
    void main() {
      vec2 q = at.xz - ${MIDDLE.toFixed(1)};
      float far = length(q);
      vec3 colour, glows = vec3(0.0);
      ${lands[name]}
      gl_FragColor = seen(colour, vec3(0.0, 1.0, 0.0), far, glows);
    }`,
});

// ---- what stands there, made of a few simple shapes ----

const colourOf = (hex) => new THREE.Color(hex).toArray();
let last = 3;
const some = () => (last = last * 48271 % 2147483647) / 2147483647;
const from = (low, high) => mix(low, high, some());
const pick = (list) => list[Math.floor(some() * list.length)];

class Shape {
  spots = [];
  normals = [];
  tints = [];

  corner(at, faces, tint, glows) {
    this.spots.push(...at);
    this.normals.push(...faces);
    this.tints.push(...tint, glows);
  }

  face(corners, tint, glows = 0) {
    const [a, b, c] = corners, [u, v] = [b, c].map((one) => one.map((n, k) => n - a[k]));
    const faces = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]], long = Math.hypot(...faces) || 1;
    for (let k = 1; k + 1 < corners.length; k++) for (const at of [a, corners[k], corners[k + 1]]) this.corner(at, faces.map((n) => n / long), tint, glows);
    return this;
  }

  // Its middle on the floor of it.
  box([x, y, z], [w, h, d], tint, glows = 0) {
    const [l, r, b, t, n, f] = [x - w / 2, x + w / 2, y, y + h, z - d / 2, z + d / 2];
    this.face([[l, t, f], [r, t, f], [r, t, n], [l, t, n]], tint, glows);
    this.face([[l, b, f], [r, b, f], [r, t, f], [l, t, f]], tint, glows);
    this.face([[r, b, n], [l, b, n], [l, t, n], [r, t, n]], tint, glows);
    this.face([[r, b, f], [r, b, n], [r, t, n], [r, t, f]], tint, glows);
    return this.face([[l, b, n], [l, b, f], [l, t, f], [l, t, n]], tint, glows);
  }

  // Round, from one height to another, each as wide as it says.
  round([x, y, z], [below, above], high, sides, tint, glows = 0) {
    const at = (nth, wide, up) => [x + Math.sin(nth / sides * TAU) * wide, y + up, z + Math.cos(nth / sides * TAU) * wide];
    for (let k = 0; k < sides; k++) {
      const [a, b] = [at(k, below, 0), at(k + 1, below, 0)];
      this.face(above ? [a, b, at(k + 1, above, high), at(k, above, high)] : [a, b, [x, y + high, z]], tint, glows);
    }
    if (above) this.face(Array.from({ length: sides }, (_, k) => at(k, above, high)), tint, glows);
    return this;
  }

  // A lump of leaves or a stone. The lower it is, the darker.
  lump([x, y, z], [w, h, d], tint, uneven = 0.12) {
    const ball = new THREE.IcosahedronGeometry(1, 1).attributes.position, bent = new Map();
    const at = (k) => {
      const p = [ball.getX(k), ball.getY(k), ball.getZ(k)], key = p.map((n) => n.toFixed(2)).join();
      if (!bent.has(key)) bent.set(key, 1 + (some() - 0.5) * 2 * uneven);
      return p.map((n, axis) => n * bent.get(key) * [w, h, d][axis] + [x, y, z][axis]);
    };
    for (let k = 0; k < ball.count; k += 3) {
      const corners = [at(k), at(k + 1), at(k + 2)], up = (corners.reduce((sum, one) => sum + one[1], 0) / 3 - y) / h;
      this.face(corners, tint.map((part) => part * mix(0.72, 1.12, up * 0.5 + 0.5)));
    }
    return this;
  }
}

const HOLDS = [['stands', 4], ['dye', 4], ['big', 3]];

// Many of one shape. Each is told where it stands, how it is turned and how big it is.
function many(shape, places, { sways = 0, paint = PLAIN } = {}) {
  const made = new THREE.InstancedBufferGeometry();
  for (const [name, wide, numbers] of [['position', 3, shape.spots], ['normal', 3, shape.normals], ['tint', 4, shape.tints]]) {
    made.setAttribute(name, new THREE.BufferAttribute(new Float32Array(numbers), wide));
  }
  for (const [name, wide] of HOLDS) made.setAttribute(name, new THREE.InstancedBufferAttribute(new Float32Array(places.flatMap((place) => place[name])), wide));
  made.instanceCount = places.length;
  const mesh = new THREE.Mesh(made, new THREE.ShaderMaterial({ uniforms: { ...all, sways: { value: sways } }, vertexShader: THING, fragmentShader: paint }));
  mesh.frustumCulled = false;
  return mesh;
}

const put = (x, z, big = 1, { turn = some() * TAU, dye = [1, 1, 1], y = 0 } = {}) => (
  { x, z, stands: [x + MIDDLE, GROUND + y, z + MIDDLE, turn], big: Array.isArray(big) ? big : [big, big, big], dye: [...dye, some()] });

// All round, about so far apart, wherever `may` says. Never on a line.
function scatter(apart, may, make) {
  const places = [], most = Math.ceil(GONE / apart);
  for (let i = -most; i <= most; i++) for (let j = -most; j <= most; j++) {
    const [x, z] = [(i + from(-0.42, 0.42)) * apart, (j + from(-0.42, 0.42)) * apart], far = Math.hypot(x, z);
    if (far < GONE - 1 && may(x, z, far)) places.push(make(x, z, far));
  }
  return places;
}

const [BARK, STONE, GRASS] = [colourOf('#6b4f3a'), colourOf('#8d8f92'), colourOf('#5f8a43')];

function conifer(tiers, tint) {
  const shape = new Shape().round([0, 0, 0], [0.13, 0.1], 0.5, 5, BARK);
  for (let k = 0; k < tiers; k++) {
    const share = k / tiers, wide = mix(0.86, 0.34, share);
    shape.round([0, 0.38 + k * 0.58, 0], [wide, 0], mix(1.15, 0.95, share), 8, tint.map((part) => part * mix(0.78, 1.14, share)));
  }
  return shape;
}

const roundTree = (tint) => new Shape().round([0, 0, 0], [0.12, 0.08], 1.1, 5, BARK).lump([0, 1.75, 0], [0.85, 0.8, 0.85], tint)
  .lump([0.5, 1.35, 0.2], [0.5, 0.42, 0.5], tint).lump([-0.42, 1.45, -0.28], [0.48, 0.42, 0.48], tint);
const bush = (tint) => new Shape().lump([0, 0.22, 0], [0.5, 0.36, 0.46], tint).lump([0.36, 0.16, 0.16], [0.32, 0.26, 0.3], tint);
const stone = () => new Shape().lump([0, 0.12, 0], [0.42, 0.3, 0.34], STONE, 0.22);
function blades(tint, high = 0.42) {
  const shape = new Shape();
  for (let k = 0; k < 6; k++) {
    const [turn, out] = [k / 6 * TAU, 0.1], [x, z] = [Math.sin(turn) * out, Math.cos(turn) * out], [a, b] = [Math.cos(turn) * 0.035, -Math.sin(turn) * 0.035];
    const tip = [x * 2.4, high * (0.75 + 0.25 * (k % 3) / 2), z * 2.4];
    shape.face([[x - a, 0, z - b], [x + a, 0, z + b], tip], tint).face([[x + a, 0, z + b], [x - a, 0, z - b], tip], tint);
  }
  return shape;
}

const [CAMP, FIRE] = [[3.4, -12.2], [4.6, -9.6]];
function forest() {
  const onPath = (x, z) => Math.abs(z - x * 0.35 - Math.sin(x * 0.24) * 2.6 - 1.5) < 1.5;
  const inCamp = (x, z) => Math.hypot(x - CAMP[0], z - CAMP[1]) < 2.4 || Math.hypot(x - FIRE[0], z - FIRE[1]) < 1.6;
  const wood = (x, z, far) => far > CLEAR + 0.6 && !onPath(x, z) && !inCamp(x, z);
  const tall = (x, z, far) => put(x, z, from(0.85, 1.25) * mix(0.95, 1.45, smooth(CLEAR, 30, far)));
  const kinds = [0, 1, 2, 3].map(() => []);
  for (const place of scatter(2.15, wood, tall)) kinds[pick([0, 0, 0, 1, 1, 2, 3])].push(place);
  const near = (x, z, far) => far > 7.6 && far < 24 && !onPath(x, z) && !inCamp(x, z);
  const mushroom = new Shape().round([0, 0, 0], [0.05, 0.04], 0.16, 5, colourOf('#efe4d0')).round([0, 0.14, 0], [0.15, 0], 0.12, 7, colourOf('#c4574a'));
  const log = new Shape();
  for (const x of [-0.55, 0.55]) log.box([x, 0, 0], [0.16, 0.16, 0.5], BARK);
  log.box([0, 0.14, 0], [1.7, 0.3, 0.34], colourOf('#7d5d43')).box([0.86, 0.17, 0], [0.03, 0.24, 0.27], colourOf('#d9b98c'));
  // Somebody is out here tonight.
  const [cloth, inside] = [colourOf('#d98a4e'), colourOf('#f7cf85')], tent = new Shape();
  for (const side of [-1, 1]) {
    const wall = [[side * 0.95, 0, 1.1], [side * 0.95, 0, -1.1], [0, 1.35, -1.1], [0, 1.35, 1.1]];
    tent.face(side > 0 ? wall : wall.toReversed(), cloth, 0.22);
  }
  tent.face([[0.95, 0, -1.1], [-0.95, 0, -1.1], [0, 1.35, -1.1]], cloth, 0.22).face([[-0.95, 0, 1.08], [0.95, 0, 1.08], [0, 1.35, 1.08]], cloth, 0.22)
    .face([[-0.36, 0, 1.1], [0.36, 0, 1.1], [0, 1.05, 1.1]], inside, 0.85);
  const fire = new Shape();
  for (let k = 0; k < 7; k++) fire.lump([Math.sin(k / 7 * TAU) * 0.42, 0.06, Math.cos(k / 7 * TAU) * 0.42], [0.13, 0.1, 0.13], STONE);
  for (const turn of [0, 2.1, 4.2]) fire.round([Math.sin(turn) * 0.12, 0, Math.cos(turn) * 0.12], [0.06, 0.05], 0.3, 5, BARK);
  fire.round([0, 0.1, 0], [0.2, 0], 0.62, 5, colourOf('#f0903c'), 1).round([0.08, 0.1, 0.06], [0.12, 0], 0.4, 5, colourOf('#ffd873'), 1);
  return [
    many(tent, [put(...CAMP, 1.15, { turn: 0.85 })]),
    many(fire, [put(...FIRE, 1.1)]),
    many(conifer(4, colourOf('#3f7350')), kinds[0], { sways: 1 }),
    many(conifer(3, colourOf('#5a8a4b')), kinds[1], { sways: 1 }),
    many(roundTree(colourOf('#7fa04a')), kinds[2], { sways: 1.2 }),
    many(roundTree(colourOf('#c08a45')), kinds[3], { sways: 1.2 }),
    many(bush(colourOf('#54803f')), scatter(3.4, (x, z, far) => near(x, z, far) && far > 8.6, (x, z) => put(x, z, from(0.7, 1.4))), { sways: 0.4 }),
    many(blades(GRASS), scatter(0.95, near, (x, z) => put(x, z, from(0.7, 1.3))), { sways: 5 }),
    many(stone(), scatter(5.2, near, (x, z) => put(x, z, from(0.5, 1.5)))),
    many(mushroom, scatter(3.6, (x, z, far) => near(x, z, far) && far < 14, (x, z) => put(x, z, from(0.8, 1.5)))),
    many(log, [put(-9.4, -3.4, 1, { turn: 0.5 }), put(6.5, -9.9, 1, { turn: 1.5 })]),
  ];
}

const WALLS = ['#e9d8c0', '#d9a58c', '#c9b8a6', '#b9c4b0', '#a8b8c6', '#e3c49a', '#c79a94', '#d6cfc6', '#9fb0a8'].map(colourOf);

function city() {
  const [houses, roofs, tanks, trees, lamps, cars] = [[], [], [], [], [], []];
  const DYES = ['#c2574c', '#e0b04c', '#5b87a8', '#e8e2d6', '#5f8f78'].map(colourOf);
  const most = Math.floor(GONE / 8);
  for (let i = -most; i <= most; i++) for (let j = -most; j <= most; j++) {
    const [x, z] = [i * 8, j * 8], far = Math.hypot(x, z);
    // Where the streets meet, at one corner of each block.
    const meets = [x + 4, z + 4];
    if (Math.max(...meets.map(Math.abs)) > 11 && Math.hypot(...meets) < GONE - 2) {
      for (const [a, b] of [[-1.45, -1.45], [1.45, 1.45]]) lamps.push(put(meets[0] + a, meets[1] + b, 1, { turn: Math.atan2(-a, -b) }));
      if (some() < 0.7) cars.push(put(meets[0] + 0.55, meets[1] + from(2, 5), 1, { turn: 0, dye: pick(DYES) }));
      if (some() < 0.7) cars.push(put(meets[0] + from(2, 5), meets[1] - 0.55, 1, { turn: TAU / 4, dye: pick(DYES) }));
    }
    if (Math.max(Math.abs(i), Math.abs(j)) < 2 || far > GONE - 3) continue;
    // Now and then a small park.
    if (some() < 0.13) {
      for (let k = 0; k < 7; k++) trees.push(put(x + from(-2.2, 2.2), z + from(-2.2, 2.2), from(0.8, 1.15)));
      continue;
    }
    const lots = pick([[[0, 0, 5.2, 5.2]], [[-1.35, 0, 2.5, 5.2], [1.35, 0, 2.5, 5.2]], [[0, -1.35, 5.2, 2.5], [0, 1.35, 5.2, 2.5]],
      [[-1.35, -1.35, 2.5, 2.5], [1.35, -1.35, 2.5, 2.5], [-1.35, 1.35, 2.5, 2.5], [1.35, 1.35, 2.5, 2.5]]]);
    for (const [a, b, w, d] of lots) {
      // Whole storeys, so no window is cut.
      const storeys = Math.round(mix(2.6, 9, smooth(14, 36, far)) * from(0.65, 1.45)), high = storeys * 0.58 + 0.3, dye = pick(WALLS);
      const at = [x + a, z + b], turn = { turn: 0, dye };
      houses.push(put(...at, [w, high, d], turn));
      roofs.push(put(...at, [w + 0.14, 1, d + 0.14], { ...turn, y: high }));
      for (let k = from(0, 2.6) | 0; k > 0; k--) tanks.push(put(at[0] + from(-0.3, 0.3) * w, at[1] + from(-0.3, 0.3) * d, from(0.7, 1.15), { y: high + 0.12, turn: 0 }));
    }
  }
  // Trees along the square.
  for (let k = -4; k <= 4; k++) for (const [x, z] of [[k * 2.3, -10], [k * 2.3, 10], [-10, k * 2.3], [10, k * 2.3]]) if (k % 2 === 0) trees.push(put(x, z, from(0.85, 1.05)));
  const white = [1, 1, 1], iron = colourOf('#3f444d');
  const lamp = new Shape().round([0, 0, 0], [0.05, 0.04], 1.5, 5, iron).box([0, 1.46, 0.16], [0.06, 0.05, 0.42], iron).box([0, 1.38, 0.32], [0.13, 0.08, 0.2], colourOf('#f6e3b5'), 1);
  const car = new Shape().box([0, 0.1, 0], [0.52, 0.24, 1.1], white).box([0, 0.34, -0.06], [0.44, 0.2, 0.58], colourOf('#3a4652'))
    .box([-0.16, 0.18, 0.55], [0.1, 0.07, 0.02], colourOf('#fff1c9'), 0.9).box([0.16, 0.18, 0.55], [0.1, 0.07, 0.02], colourOf('#fff1c9'), 0.9);
  for (const [x, z] of [[-0.25, 0.33], [0.25, 0.33], [-0.25, -0.33], [0.25, -0.33]]) car.box([x, 0, z], [0.08, 0.2, 0.22], colourOf('#23262b'));
  const tank = new Shape().round([0, 0.25, 0], [0.26, 0.26], 0.42, 8, colourOf('#9b7457')).round([0, 0.67, 0], [0.3, 0], 0.18, 8, colourOf('#6d5647'));
  for (const [x, z] of [[-0.15, -0.15], [0.15, -0.15], [-0.15, 0.15], [0.15, 0.15]]) tank.box([x, 0, z], [0.04, 0.26, 0.04], iron);
  return [
    many(new Shape().box([0, 0, 0], [1, 1, 1], white), houses, { paint: HOUSE }),
    many(new Shape().box([0, 0, 0], [1, 0.12, 1], [0.8, 0.78, 0.78]), roofs),
    many(tank, tanks),
    many(roundTree(colourOf('#6f9a52')), trees, { sways: 1.2 }),
    many(lamp, lamps),
    many(car, cars),
  ];
}

function river() {
  const S = Math.SQRT1_2;
  // How far from the middle of the water, seen as the river lies.
  const off = (x, z) => Math.abs(-(x + z) * S - bed((x - z) * S));
  const at = (across, along) => [(across - along) * S, (-across - along) * S];
  const land = (far, apart) => (x, z, out) => out > far && off(x, z) > apart;
  const reeds = blades(colourOf('#7d9a4c'), 1.05).round([0.06, 0.5, 0], [0.035, 0.03], 0.34, 5, colourOf('#7a4f33')).round([-0.1, 0.4, 0.08], [0.035, 0.03], 0.3, 5, colourOf('#7a4f33'));
  const plank = colourOf('#a97e58'), rail = colourOf('#8a6344'), bridge = new Shape();
  // It rises a little in the middle.
  const rises = (z) => 0.95 * Math.cos(z / 4.4 * Math.PI / 2) ** 0.8;
  for (let k = -10; k <= 10; k++) bridge.box([0, rises(k * 0.4), k * 0.4], [1.5, 0.1, 0.34], plank.map((part) => part * (0.88 + 0.24 * some())));
  for (const x of [-0.72, 0.72]) for (let k = -5; k <= 5; k++) {
    bridge.box([x, rises(k * 0.8) - 0.02, k * 0.8], [0.09, 0.62, 0.09], rail);
    if (k < 5) bridge.box([x, rises(k * 0.8 + 0.4) + 0.5, k * 0.8 + 0.4], [0.07, 0.07, 0.86], rail);
  }
  const boat = new Shape(), wood = colourOf('#b5523f'), inner = colourOf('#d8b088');
  const hull = (t, wide, high) => { const w = Math.sqrt(Math.max(0, 1 - t * t)) * wide; return [[-w, high, t], [w, high, t]]; };
  for (let k = -6; k < 6; k++) {
    const [t, u] = [k / 6, (k + 1) / 6], [[a, b], [c, d]] = [hull(t, 0.42, 0.34), hull(u, 0.42, 0.34)], [[e, f], [g, h]] = [hull(t, 0.26, 0.02), hull(u, 0.26, 0.02)];
    boat.face([a, e, g, c], wood).face([b, d, h, f], wood).face([a, c, g, e], inner).face([b, f, h, d], inner).face([[...e.with(1, 0.08)], [...g.with(1, 0.08)], [...h.with(1, 0.08)], [...f.with(1, 0.08)]], inner);
  }
  boat.box([0, 0.2, 0.05], [0.7, 0.05, 0.2], rail).box([0, 0.2, -0.45], [0.6, 0.05, 0.18], rail);
  const [over, there] = [-7.5, 5.5], [spans, floats] = [at(over, bed(over)), at(there, bed(there) + 0.4)];
  const cottage = new Shape().box([0, 0, 0], [2.4, 1.3, 1.8], colourOf('#efe3d0')).box([0.85, 1.6, 0.3], [0.32, 1, 0.32], colourOf('#a5776a'));
  const [roof, light] = [colourOf('#b0604c'), colourOf('#f7d58c')];
  cottage.face([[-1.4, 1.2, 1.1], [1.4, 1.2, 1.1], [1.4, 2.35, 0], [-1.4, 2.35, 0]], roof).face([[1.4, 1.2, -1.1], [-1.4, 1.2, -1.1], [-1.4, 2.35, 0], [1.4, 2.35, 0]], roof)
    .face([[1.2, 1.3, 0.9], [1.2, 1.3, -0.9], [1.2, 2.25, 0]], colourOf('#efe3d0')).face([[-1.2, 1.3, -0.9], [-1.2, 1.3, 0.9], [-1.2, 2.25, 0]], colourOf('#efe3d0'))
    .box([-0.6, 0.45, 0.91], [0.42, 0.46, 0.03], light, 0.8).box([0.65, 0.45, 0.91], [0.42, 0.46, 0.03], light, 0.8).box([0.02, 0, 0.91], [0.42, 0.85, 0.03], colourOf('#6f7f5c'));
  const home = at(10.5, 9.5);
  const free = (x, z) => Math.hypot(x - home[0], z - home[1]) > 3 && Math.hypot(x - spans[0], z - spans[1]) > 5;
  const wide = land(CLEAR + 0.5, 4.6), trees = [[], [], []];
  for (const place of scatter(4.3, (x, z, far) => wide(x, z, far) && free(x, z) && some() < 0.62, (x, z, far) => put(x, z, from(0.95, 1.4) * mix(1, 1.25, smooth(12, 34, far))))) trees[pick([0, 0, 1, 2])].push(place);
  return [
    many(roundTree(colourOf('#86a94f')), trees[0], { sways: 1.2 }),
    many(roundTree(colourOf('#e2a3a0')), trees[1], { sways: 1.2 }),
    many(conifer(4, colourOf('#4d8060')), trees[2], { sways: 1 }),
    many(blades(GRASS), scatter(1.25, (x, z, far) => far > 7.8 && far < 26 && off(x, z) > 3.8, (x, z) => put(x, z, from(0.7, 1.3))), { sways: 5 }),
    many(reeds, scatter(0.8, (x, z, far) => far > 8 && off(x, z) > 2.5 && off(x, z) < 3.1 && some() < 0.6 && free(x, z), (x, z) => put(x, z, from(0.75, 1.2))), { sways: 2.4 }),
    many(stone(), scatter(1.7, (x, z, far) => far > 8 && off(x, z) > 2.2 && off(x, z) < 3.6 && some() < 0.45, (x, z) => put(x, z, from(0.4, 1.3)))),
    many(bridge, [put(...spans, 1, { turn: TAU / 8 })]),
    many(boat, [put(...floats, 1.25, { turn: -TAU / 8 + 0.35, y: -0.02 })]),
    many(cottage, [put(...home, 1.15, { turn: TAU / 8 })]),
  ];
}

const PLACES = { forest, city, river };

// ---- which one it is ----

const comes = eased(0, 5), blows = weather.wind;
const made = {};
// What is there, and what is wanted: a place by its name, a colour, or nothing for only the sky.
let there = null, wanted = null, own = null;

const nameOf = (behind) => (typeof behind === 'string' && behind in PLACES ? behind : null);

// Each is made once, the first time it is wanted. Always the same ones, so two pictures of it can be compared.
function placeOf(name) {
  if (made[name]) return made[name];
  last = 3;
  const group = new THREE.Group(), land = new THREE.Mesh(new THREE.CircleGeometry(GONE + 1, 72), landPaint(name));
  land.rotation.x = -Math.PI / 2;
  land.position.set(MIDDLE, GROUND, MIDDLE);
  group.add(land, ...PLACES[name]());
  group.traverse((one) => { if (one.isMesh) one.castShadow = one.receiveShadow = false; });
  group.visible = false;
  scene.add(group);
  return (made[name] = group);
}

export function set(behind, now = false) {
  wanted = nameOf(behind);
  own = behind?.colour ?? null;
  comes.to = wanted && wanted === there ? 1 : 0;
  if (now) {
    show(wanted);
    comes.at = comes.to;
  }
}

function show(name) {
  if (there) made[there].visible = false;
  there = name;
  if (there) placeOf(there).visible = true;
  comes.to = there ? 1 : 0;
}

export const isMoving = () => !is_there(comes) || wanted !== there;
// The place that is there, by its name, and all of it.
export const placeNow = () => there;
export const group = () => made[there];
// It isn't the whole window that it is drawn on this time.
export const drawnOn = (wide, high) => all.screen.value.set(wide, high);

// Before each picture. The old one is gone before the new one comes.
export function grow(dt) {
  if (wanted !== there && comes.at === 0) show(wanted);
  step(comes, dt);
}

// ---- its sky ----

const [colour, other] = [new THREE.Color(), new THREE.Color()];
const toward = (hex, to, share) => `#${colour.set(hex).lerp(other.set(to), share).getHexString()}`;
let skies = null, skiesOf = null;

// The colours of the sky as the room has them, or the user's own: by day, at night, as the sun goes down, and in the rain.
export function skyOf(usual) {
  if (!own) return usual;
  if (skiesOf !== own) {
    skiesOf = own;
    const kinds = (is) => [is, toward(is, '#10142c', 0.72), toward(is, '#7d5f78', 0.3), toward(is, '#6d7c84', 0.4)];
    skies = [toward(own, '#ffffff', 0.16), own, toward(own, '#000000', 0.22)].map(kinds);
  }
  return skies;
}

const bytes = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
// Whether words over it have to be dark.
export const isPale = (hex) => { const [r, g, b] = bytes(hex); return r * 0.3 + g * 0.59 + b * 0.11 > 0.66; };

// The same light as the room's, gentler.
export function shine(colours, { sun, sky, front, dark, centre }) {
  if (!there) return;
  all.comes.value = comes.at;
  all.dark.value = dark;
  all.wind.value = blows.at;
  all.white.value = weather.snow.at;
  all.wet.value = weather.rain.at;
  all.sky.value.forEach((value, nth) => value.set(...bytes(colours[nth])));
  all.screen.value.set(innerWidth, innerHeight).multiplyScalar(pixels.value);
  all.toward.value.set(camera.position.x - centre.x.at, camera.position.z - centre.z.at).normalize();
  all.way.value.copy(sun.position).sub(sun.target.position).normalize();
  const light = (into, from, strong) => into.value.set(from.color.r, from.color.g, from.color.b).multiplyScalar(strong);
  light(all.sunny, sun, sun.intensity * 0.42);
  light(all.high, sky, sky.intensity * 0.5 + front.intensity * 0.12);
  all.low.value.set(sky.groundColor.r, sky.groundColor.g, sky.groundColor.b).multiplyScalar(sky.intensity * 0.62);
}
