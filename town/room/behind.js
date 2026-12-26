// What is behind the room: a forest, the roof of a house in a city, or a river, or a colour, or only the sky. Blender made the places
// (`town/places/`); what of them moves, lights up or gets in the way is told by its name there. All of it is softer than the room,
// melts into the sky before it ends, and what would stand between you and the room makes way.

import { eased, is_there, mix, smooth, step } from './eased.js';
import { readModel } from './models.js';
import { pixels, sky as weather } from './weather.js';

const TAU = Math.PI * 2;
// Between the places on the floor, which is where it lies round, and how high its ground is.
const MIDDLE = 3.2;
export const GROUND = -1.73;
// How far each goes, how much of the sun comes through leaves, what colour the sun has in it, how much of the sky's light gets in,
// and what it goes over into further off: by day and at night.
// `brush`: how fine the dabs are, how much their tone differs, and how much their warmth does.
const PLACES = {
  forest: { ends: 31, dapples: 1, sun: [1.22, 1.1, 0.8], open: 0.84, air: '#4d7a69', night: '#142b33', haze: ['#28473c', '#0b1a24'], from: 9, brush: [1.25, 0.4, 0.9] },
  city: { ends: 60, dapples: 0, sun: [1.5, 1.18, 0.84], open: 0.8, air: '#8d9cab', night: '#222c50', haze: ['#8c8794', '#1a2038'], from: 11, brush: [1.4, 0.3, 0.6] },
  river: { ends: 31, dapples: 0, sun: [1.24, 1.08, 0.78], open: 1, air: '#93b8c2', night: '#1b3854', haze: ['#8fb3b0', '#12283a'], from: 14, brush: [1.25, 0.32, 0.8] },
};
const LIGHTS = 4;
// The shadows reach this far, and are drawn on so many dots.
const SHADE = 19, SHADE_DOTS = 2048;

const vec = (x = 0, y = 0, z = 0) => ({ value: new THREE.Vector3(x, y, z) });
// In seconds since the page began, for all that lives there. It stands still when things should.
const lives = { value: 0 };
const all = {
  toward: { value: new THREE.Vector2(0, 1) }, screen: { value: new THREE.Vector2(1, 1) }, lives, comes: { value: 0 }, dark: { value: 0 }, ends: { value: 31 }, rise: { value: 0.6 }, haze: vec(),
  wind: { value: 0 }, white: { value: 0 }, wet: { value: 0 }, dapples: { value: 0 }, from: { value: 9 }, brush: vec(1, 0.44, 1), way: vec(0, 1, 0), sunny: vec(), high: vec(), low: vec(),
  sky: { value: [vec(), vec(), vec()].map(({ value }) => value) },
  lampAt: { value: Array.from({ length: LIGHTS }, () => new THREE.Vector3()) }, lampIs: { value: Array.from({ length: LIGHTS }, () => new THREE.Vector3()) },
  shade: { value: null }, shaded: { value: new THREE.Matrix4() },
};

// ---- how it is painted ----

const NOISE = `
  float hash(vec2 at) { return fract(sin(dot(at, vec2(41.3, 289.1))) * 43758.5453); }
  float noise(vec2 at) {
    vec2 cell = floor(at), in_ = fract(at);
    in_ *= in_ * (3.0 - 2.0 * in_);
    return mix(mix(hash(cell), hash(cell + vec2(1.0, 0.0)), in_.x), mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), in_.x), in_.y);
  }
`;

const MOVES = `
  attribute vec3 color;
  // What it is held by: it makes way as one thing.
  attribute vec3 stands;
  uniform vec2 toward;
  uniform float lives, comes, wind, sways, waves, line, ends, rise;
  varying vec3 tint, faces, at, was;
  varying float is, high;
  void main() {
    vec4 here = modelMatrix * vec4(position, 1.0);
    was = here.xyz;
    // Cloth on a line: the lower, the further it goes.
    float hangs = max(0.0, line - here.y);
    here.xz += vec2(0.92, 0.35) * waves * hangs * (sin(lives * 3.1 + (here.x + here.z) * 1.9 + hangs * 1.7) * (0.05 + wind * 0.22) + wind * 0.3);
    high = here.y - (${GROUND.toFixed(2)});
    vec2 held = stands.x > 900.0 ? here.xz : stands.xy, out_ = held - ${MIDDLE.toFixed(1)};
    // It sinks where it would hide the room, which takes more the further it is this way. Beside it, it may be as high as it likes, but for what is so near that only its leaves would be seen.
    float front = dot(out_, toward), side = length(out_ - toward * front), reach = 1.2 + min(2.0, max(0.0, front - 6.0) * rise);
    is = 1.0 - smoothstep(4.9, 5.2, front) * (1.0 - smoothstep(8.2, 8.5, side - max(0.0, front - 6.0) * 0.5)) * (stands.x > 900.0 ? smoothstep(reach, reach + 1.2, high) : smoothstep(reach, reach + 0.3, stands.z));
    is *= smoothstep(0.0, 1.0, comes * 2.2 - length(out_) / ends * 1.2);
    float gust = 0.18 + wind * (0.7 + 0.3 * sin(lives * 0.9 + held.x * 0.2)), up = max(0.0, high);
    here.xz += vec2(0.92, 0.35) * sways * gust * min(up * up * 0.012, 0.5) * (0.5 + sin(lives * 1.7 + held.x + here.z * 0.6));
    // One thing goes down in one piece. A wall gets lower.
    here.y -= (stands.x > 900.0 ? up : stands.z + 0.3) * (1.0 - is);
    tint = color;
    faces = mat3(modelMatrix) * normal;
    at = here.xyz;
    gl_Position = projectionMatrix * viewMatrix * here;
  }
`;

const SEEN = `
  uniform vec3 way, sunny, high_, low, haze, brush, sky[3], lampAt[${LIGHTS}], lampIs[${LIGHTS}];
  uniform vec2 screen;
  uniform float lives, comes, dark, white, wet, dapples, ends, from;
  uniform sampler2D shade;
  uniform mat4 shaded;
  // The page's own sky, right there on the screen.
  vec3 skyHere() {
    vec2 at = vec2(gl_FragCoord.x / screen.x, 1.0 - gl_FragCoord.y / screen.y);
    float out_ = length((at - vec2(0.5, 0.46)) / vec2(0.7071, 0.7637));
    return out_ < 0.52 ? mix(sky[0], sky[1], out_ / 0.52) : mix(sky[1], sky[2], min(1.0, (out_ - 0.52) / 0.48));
  }
  float sunAt(vec3 at, vec3 faces) {
    vec3 on = (shaded * vec4(at + faces * 0.05, 1.0)).xyz * 0.5 + 0.5;
    float far = length(at.xz - ${MIDDLE.toFixed(1)}), sun = 0.0;
    if (far > ${(SHADE - 0.5).toFixed(1)} || on.z > 1.0) return 1.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) sun += step(on.z - 0.0016, texture2D(shade, on.xy + vec2(x, y) * ${(1.3 / SHADE_DOTS).toFixed(7)}).r);
    return mix(sun / 9.0, 1.0, smoothstep(${(SHADE - 4).toFixed(1)}, ${(SHADE - 0.5).toFixed(1)}, far));
  }
  vec2 two(vec2 at) {
    vec3 by = fract(vec3(at.xyx) * vec3(0.1031, 0.1030, 0.0973));
    by += dot(by, by.yzx + 33.33);
    return fract((by.xx + by.yz) * by.zy);
  }
  // Dabs of paint. Says where the middle of this one is from here, and in z and w what it is like: two numbers of its own.
  vec4 dabOf(vec2 at, out float rim) {
    vec2 cell = floor(at), own = vec2(0.0), to = vec2(0.0);
    float first = 9.0, second = 9.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) {
      vec2 next = cell + vec2(x, y), is = two(next), way_ = next + 0.12 + 0.76 * is - at;
      float far = dot(way_, way_);
      if (far < first) second = first, first = far, own = is, to = way_;
      else second = min(second, far);
    }
    rim = sqrt(second) - sqrt(first);
    return vec4(to, own);
  }
  // Lit, and as far into the sky as it is away. What glows does so through some of the haze.
  vec4 seen(vec3 colour, vec3 at, vec3 was, vec3 faces, vec3 glows) {
    // The ground is one soft thing, however it was cut.
    if (faces.y > 0.7) faces = normalize(mix(faces, vec3(0.0, 1.0, 0.0), 0.88));
    float up = faces.y * 0.5 + 0.5, far = length(at.xz - ${MIDDLE.toFixed(1)});
    // It is painted in dabs, which lie on the thing itself: each has a tone of its own, and the light on it is one light.
    bool lies = abs(faces.y) > 0.6;
    vec2 on = lies ? was.xz : vec2(was.x * abs(faces.z) + was.z * abs(faces.x), was.y);
    float rim;
    vec2 long_ = lies ? vec2(5.4, 4.0) : vec2(5.8, 2.9), stroke;
    long_ *= brush.x;
    stroke = (on + vec2(noise(on * 1.1), noise(on * 1.1 + 5.0)) * 0.45 / brush.x) * long_;
    vec4 dab = dabOf(stroke, rim);
    float clear = smoothstep(1.0, 0.4, max(length(dFdx(stroke)), length(dFdy(stroke)))), patch_ = noise(on * 0.55 + 11.0) - 0.5;
    vec2 middle = lies ? dab.xy / long_ * clear : vec2(0.0);
    colour *= 1.0 + ((dab.z - 0.5) * brush.y - 0.08 * smoothstep(0.16, 0.0, rim)) * clear + patch_ * 0.3 * brush.z;
    colour *= mix(vec3(0.88, 0.98, 1.12), vec3(1.14, 1.03, 0.8), clamp(0.5 + ((dab.w - 0.5) * clear + patch_ * 0.7) * brush.z, 0.0, 1.0));
    colour = mix(colour, vec3(0.5, 0.6, 0.77) * (1.0 + (dab.z - 0.5) * 0.22 * clear + patch_ * 0.24), white * smoothstep(0.35, 0.8, faces.y));
    colour *= 1.0 - wet * 0.18;
    float sun = max(0.0, dot(faces, way));
    if (sun > 0.0) {
      sun *= sunAt(at + vec3(middle.x, 0.0, middle.y) * 0.7, faces);
      // Through the leaves it comes in spots, which wander a little.
      vec2 spot = (at.xz + middle - way.xz / max(way.y, 0.25) * at.y) * 0.85 + vec2(sin(lives * 0.31), cos(lives * 0.23)) * 0.12;
      sun *= mix(1.0, 0.1 + 1.5 * smoothstep(0.47, 0.62, noise(spot) * 0.6 + noise(spot * 2.3 + 3.0) * 0.4), dapples);
    }
    vec3 lit = mix(low, high_, up) + sunny * sun;
    for (int nth = 0; nth < ${LIGHTS}; nth++) {
      vec3 to = lampAt[nth] - at;
      float near = dot(to, to);
      lit += lampIs[nth] * (0.35 + 0.65 * max(0.0, dot(faces, to) / sqrt(near + 0.001))) / (1.0 + near * 0.55) * smoothstep(90.0, 20.0, near);
    }
    float last = mix(8.0, ends, comes), away = smoothstep(last * 0.62, last, far);
    if (away > 0.992) discard;
    vec3 shown = pow(max(colour * lit, 0.0), vec3(1.0 / 2.2));
    // A fine dotted grain, stronger where it is dark.
    vec2 dot_ = fract(gl_FragCoord.xy / 3.0) - 0.5;
    shown *= 1.0 - 0.1 * smoothstep(0.35, 0.1, length(dot_)) * (1.0 - dot(shown, vec3(0.3, 0.59, 0.11)));
    shown = mix(shown, haze, 0.05 + 0.7 * smoothstep(from, from + 18.0, far));
    shown = mix(shown, skyHere(), away);
    return vec4(shown + glows * (1.0 - away * 0.85), 1.0);
  }
`;

const THING = `
  ${NOISE} ${SEEN}
  uniform vec3 dye, glow;
  uniform float glows;
  varying vec3 tint, faces, at, was;
  varying float is, high;
  void main() {
    // What has made way is gone but for the ground it stood on.
    if (is < 0.06 && high > 0.14) discard;
    vec3 out_ = normalize(faces) * (gl_FrontFacing ? 1.0 : -1.0), colour = tint * dye;
    gl_FragColor = seen(colour * (1.0 + glows * 0.6), at, was, out_, (pow(colour, vec3(0.45)) * 0.75 + 0.1) * glows + glow);
  }
`;

// The water has the sky in it, and the light in strokes that go with the stream. At night the stars are in it.
const WATER = `
  ${NOISE} ${SEEN}
  varying vec3 tint, faces, at;
  varying float is, high;
  float bed(float across) { return 15.0 + sin(across * 0.13 + 0.6) * 3.4 + sin(across * 0.05) * 2.5; }
  void main() {
    vec2 q = at.xz - ${MIDDLE.toFixed(1)};
    float across = (q.x - q.y) * 0.7071, along = -(q.x + q.y) * 0.7071, off = abs(along - bed(across));
    vec2 stream = vec2(across * 0.45 - lives * 0.5, along * 2.1);
    float strokes = smoothstep(0.66, 0.8, noise(stream) * 0.65 + noise(stream * 2.3 + 5.0) * 0.35);
    vec3 colour = mix(pow(sky[0], vec3(2.2)) * 0.6, vec3(0.03, 0.2, 0.27), 0.5 + 0.3 * smoothstep(2.6, 0.4, off));
    vec3 glows = vec3(0.16, 0.2, 0.2) * strokes * mix(1.0, 0.45, dark) + vec3(0.1) * smoothstep(2.2, 2.6, off);
    // The rings where rain lands.
    vec2 cell = floor(q * 1.4), in_ = fract(q * 1.4) - 0.5;
    float gone = fract(lives * 0.9 + hash(cell)), ring = abs(length(in_ - (vec2(hash(cell + 2.0), hash(cell + 5.0)) - 0.5) * 0.4) - gone * 0.4);
    glows += vec3(0.24) * wet * smoothstep(0.05, 0.01, ring) * (1.0 - gone);
    vec2 star = fract(q * 1.9) - 0.5, whose = floor(q * 1.9);
    glows += vec3(0.75, 0.8, 0.95) * dark * (1.0 - wet) * step(0.9, hash(whose)) * smoothstep(0.09, 0.02, length(star + (vec2(hash(whose + 3.0), hash(whose + 9.0)) - 0.5) * 0.7));
    gl_FragColor = seen(colour, at, at, vec3(0.0, 1.0, 0.0), glows);
  }
`;

const CASTS = 'varying float is, high; void main() { if (is < 0.06 || high < 0.03) discard; gl_FragColor = vec4(1.0); }';

function paintOf(fragment, own) {
  const uniforms = { ...all, high_: all.high, ...own };
  const paint = new THREE.ShaderMaterial({ uniforms, vertexShader: MOVES, fragmentShader: fragment, side: THREE.DoubleSide });
  // The same, as the sun sees it.
  const casts = new THREE.ShaderMaterial({ uniforms, vertexShader: MOVES, fragmentShader: CASTS, side: THREE.DoubleSide });
  return { paint, casts };
}

// ---- what of it holds together ----

// Too wide to be one thing: the ground, a wall, a path. Each corner of those makes way by itself.
const WIDE = 7;
const BY_ITSELF = 999;
// So low that it never has to make way.
const STAYS = -1;

// Everything that hangs together makes way as one. Found by the corners its faces share.
function holding(mesh, middles) {
  const { position } = mesh.geometry.attributes, corners = mesh.geometry.index.array, many = position.count, dot = new THREE.Vector3();
  const [where, same, known] = [new Float32Array(many * 3), new Uint32Array(many), new Map()];
  for (let k = 0; k < many; k++) {
    dot.fromBufferAttribute(position, k).applyMatrix4(mesh.matrixWorld).toArray(where, k * 3);
    // Three numbers in one that is still exact.
    const key = (Math.round((dot.x + 100) * 250) * 65536 + Math.round((dot.y + 100) * 250)) * 65536 + Math.round((dot.z + 100) * 250);
    same[k] = known.get(key) ?? (known.set(key, k), k);
  }
  const first = (k) => {
    while (same[k] !== k) k = same[k] = same[same[k]];
    return k;
  };
  for (let k = 0; k < corners.length; k += 3) for (const other of [corners[k + 1], corners[k + 2]]) same[first(other)] = first(corners[k]);
  const boxes = new Map(), covers = new Map(), stands = new Float32Array(many * 3);
  for (let k = 0; k < many; k++) {
    const [x, z, y, of] = [where[k * 3], where[k * 3 + 2], where[k * 3 + 1] - GROUND, first(k)], box = boxes.get(of);
    if (box) [box[0], box[1], box[2], box[3], box[4], box[5]] = [Math.min(box[0], x), Math.max(box[1], x), Math.min(box[2], z), Math.max(box[3], z), Math.max(box[4], y), Math.min(box[5], y)];
    else boxes.set(of, [x, x, z, z, y, y]);
  }
  const [one, two] = [new THREE.Vector3(), new THREE.Vector3()];
  for (let k = 0; k < corners.length; k += 3) {
    const [a, b, c] = [corners[k] * 3, corners[k + 1] * 3, corners[k + 2] * 3], of = first(corners[k]);
    one.set(where[b] - where[a], where[b + 1] - where[a + 1], where[b + 2] - where[a + 2]);
    two.set(where[c] - where[a], where[c + 1] - where[a + 1], where[c + 2] - where[a + 2]);
    covers.set(of, (covers.get(of) ?? 0) + one.cross(two).length() / 2);
  }
  // Posts and wires hide nothing, so they stay where they are.
  const isThin = (of, box) => { const long = Math.max(box[1] - box[0], box[3] - box[2], box[4] - box[5]); return long > 1.2 && covers.get(of) < long * 0.5; };
  // A thing of several parts goes as its widest one does: a lid with its barrel, a pot with its shelf.
  const across = ([left, right, back, front]) => Math.max(right - left, front - back);
  const wide = [...boxes].filter(([of, box]) => across(box) > 0.9 && across(box) <= WIDE && !isThin(of, box)).sort(([, a], [, b]) => across(b) - across(a)).map(([, box]) => ({ box, top: box[4] }));
  const partOf = ([left, right, back, front]) => wide.find(({ box }) => (left + right) / 2 > box[0] - 0.5 && (left + right) / 2 < box[1] + 0.5 && (back + front) / 2 > box[2] - 0.5 && (back + front) / 2 < box[3] + 0.5);
  // What stands much higher is only beside it.
  const parts = new Map([...boxes].map(([of, box]) => [of, across(box) > WIDE ? null : partOf(box)]).map(([of, part]) => [of, part && boxes.get(of)[4] < part.box[4] * 1.6 + 0.3 ? part : null]));
  // Leaves up in the air belong to the tree that is nearest.
  const trees = wide.filter(({ box }) => box[4] > 3 && box[5] < 0.6);
  for (const [of, box] of boxes) if (trees.length && box[5] > 0.9 && across(box) < 2) {
    const far = (tree) => Math.hypot(box[0] + box[1] - tree.box[0] - tree.box[1], box[2] + box[3] - tree.box[2] - tree.box[3]) / 2;
    const nearest = trees.reduce((one, other) => (far(other) < far(one) ? other : one));
    if (far(nearest) < 5) parts.set(of, nearest);
  }
  for (const [of, part] of parts) if (part) part.top = Math.max(part.top, boxes.get(of)[4]);
  const held = new Map([...boxes].map(([of, itself]) => {
    const part = parts.get(of), [left, right, back, front] = part?.box ?? itself, top = part?.top ?? itself[4];
    const at = [(left + right) / 2, (back + front) / 2];
    // What is on a house goes with the house.
    const house = middles.find(({ box }) => at[0] > box.min.x - 0.6 && at[0] < box.max.x + 0.6 && at[1] > box.min.z - 0.6 && at[1] < box.max.z + 0.6);
    return [of, house ? house.at : !part && isThin(of, itself) ? [...at, STAYS] : Math.max(right - left, front - back) > WIDE ? [BY_ITSELF, 0, 0] : [...at, top]];
  }));
  for (let k = 0; k < many; k++) stands.set(held.get(first(k)), k * 3);
  return stands;
}

const every = (many, at) => {
  const stands = new Float32Array(many * 3);
  for (let k = 0; k < many; k++) stands.set(at, k * 3);
  return stands;
};

// ---- what moves and lights up, by its name ----

const kindOf = (name) => name.split(/[- ]/)[0];
// How much the wind bends each.
const SWAYS = { trunk: 0.35, far: 0.3, willow: 1.6, reeds: 9, lilies: 0.4, plants: 9 };
// They go as one, from where they stand.
const AS_ONE = ['trunk', 'willow', 'boat', 'tank'];
// They go elsewhere, so where they are is where they stand.
const GOES = ['car', 'train', 'ducks'];
// What hangs between two posts stays with them.
const HANGS = ['bulbs', 'washing'];
const wave = (every_, from = 0) => Math.sin((lives.value / every_ + from) * TAU);
const chance = (nth) => { const is = Math.sin(nth * 78.233 + 4.1) * 43758.5453; return is - Math.floor(is); };

// Each is told of itself, how dark it is, and the hour. What it answers is how much it glows.
const LIVES = {
  lantern: ({ node, nth }) => {
    const much = 0.035 + weather.wind.at * 0.16;
    node.rotation.set(wave(3.1, nth * 0.37) * much, 0, wave(2.6, nth * 0.61) * much);
  },
  flame: ({ node, scale }, dark) => {
    const big = mix(0.55, 1, dark);
    node.scale.set(scale.x * big * (1 + wave(0.37) * 0.05), scale.y * big * (1 + wave(0.29) * 0.1 + wave(0.83) * 0.08), scale.z * big);
    return mix(0.3, 0.5, dark) * (1 + wave(0.23) * 0.1);
  },
  // Now and then they open, look about, close once or twice and are gone.
  eyes: ({ node, scale }, dark) => {
    const at = lives.value % 31, open = smooth(6, 6.4, at) * (1 - smooth(13.5, 13.8, at)), shuts = [8.4, 11.2, 11.6].some((one) => at > one && at < one + 0.14);
    node.visible = dark > 0.55 && open > 0;
    node.scale.y = scale.y * (shuts ? 0.06 : open);
    return node.visible ? 0.9 : 0;
  },
  sign: ({}, dark) => dark * (0.8 + 0.2 * wave(4.6)),
  tv: ({}, dark) => dark * (0.55 + 0.3 * noiseAt(lives.value * 2.4)),
  // Some go on early and off late, each group at its own time.
  lit: ({ nth }, dark, at) => {
    const on = smooth(0.12 + nth * 0.17, 0.3 + nth * 0.17, dark), late = at < 12 ? at + 24 : at, off = 22.8 + nth * 0.9;
    return on * (nth === 3 ? 1 : 1 - smooth(off, off + 0.2, late) * smooth(12, 13, late));
  },
  someone: ({ node, stood }, dark) => {
    node.visible = dark > 0.35;
    node.position.x = stood.x + wave(23) * 0.12;
  },
  washing: () => {},
  car: ({ node, stood, runs, nth }, dark) => {
    const speed = 4.2 + chance(nth) * 2.4, gone = (lives.value * speed + chance(nth + 20) * runs) % runs;
    node.position.copy(stood).addScaledVector(ahead(node), gone);
    node.visible = dark > 0.05;
    return dark * smooth(0, 3, gone) * (1 - smooth(runs - 3, runs, gone));
  },
  // It comes by, and then not for a while.
  train: ({ node, stood, runs }, dark) => {
    const gone = lives.value % 55 * 6.5;
    node.visible = gone < runs;
    node.position.copy(stood).addScaledVector(ahead(node), Math.min(gone, runs));
    return dark;
  },
  boat: ({ node, stood }) => {
    node.position.y = stood.y + wave(3.4) * 0.025;
    node.rotation.set(wave(4.1) * 0.02, node.userData.turn.y, wave(2.9, 0.3) * (0.03 + weather.wind.at * 0.04));
  },
  ducks: ({ node, stood }) => {
    const [along, across] = [wave(44) * 1.5, wave(27, 0.2) * 0.18];
    node.position.set(stood.x + (along + across) * Math.SQRT1_2, stood.y + wave(2.3) * 0.012, stood.z + (across - along) * Math.SQRT1_2);
  },
};
const noiseAt = (at) => { const cell = Math.floor(at); return mix(chance(cell), chance(cell + 1), smooth(0, 1, at - cell)) * 2 - 1; };
const forward = new THREE.Vector3();
const ahead = (node) => forward.set(0, 0, 1).applyQuaternion(node.quaternion);

// ---- what is so small that it is only a dot, or only light ----

const DOTS = `
  attribute vec2 own;
  uniform float lives, comes, dark, dots, wind;
  varying float shows, isSmoke;
  void main() {
    vec3 at = (modelMatrix * vec4(position, 1.0)).xyz;
    isSmoke = own.y;
    float across;
    if (isSmoke > 0.5) {
      float gone = fract(lives * 0.16 + own.x);
      at += vec3(sin(lives * 0.7 + own.x * 20.0) * 0.12 + wind * gone * 1.6, 0.35 + gone * 2.9, cos(lives * 0.6 + own.x * 30.0) * 0.1 + wind * gone * 0.6);
      across = 0.16 + gone * 0.5;
      shows = smoothstep(0.0, 0.15, gone) * (1.0 - gone) * 0.16;
    } else {
      float t = lives * 0.35 + own.x * 40.0;
      at += vec3(sin(t * 1.3) + sin(t * 0.61 + 2.0), sin(t * 0.9 + own.x * 9.0) * 0.45, cos(t * 1.1) + sin(t * 0.47)) * 0.6;
      across = 0.11;
      shows = smoothstep(0.35, 0.8, dark) * smoothstep(0.1, 0.9, sin(lives * (0.9 + own.x * 0.8) + own.x * 60.0) * 0.5 + 0.5);
    }
    shows *= comes;
    vec4 seen = viewMatrix * vec4(at, 1.0);
    gl_Position = projectionMatrix * seen;
    gl_PointSize = max(2.0, across * projectionMatrix[1][1] * dots / -seen.z);
  }
`;
const DOT = `
  uniform float dark;
  varying float shows, isSmoke;
  void main() {
    float near = max(0.0, 1.0 - length(gl_PointCoord - 0.5) * 2.0);
    vec3 colour = isSmoke > 0.5 ? mix(vec3(0.82, 0.82, 0.84), vec3(0.3, 0.3, 0.36), dark) : mix(vec3(0.75, 0.9, 0.3), vec3(1.0, 1.0, 0.8), smoothstep(0.6, 1.0, near));
    gl_FragColor = vec4(colour, shows * (isSmoke > 0.5 ? near : near * near * 1.6));
  }
`;
const dots = { value: 1 };

function dotsOf(flies, fire) {
  const [spots, own] = [[], []], at = new THREE.Vector3();
  for (const [nth, fly] of flies.entries()) spots.push(...fly.getWorldPosition(at).toArray()), own.push(chance(nth), 0);
  if (fire) for (let k = 0; k < 9; k++) spots.push(...fire.getWorldPosition(at).toArray()), own.push(k / 9, 1);
  if (!spots.length) return null;
  const shape = new THREE.BufferGeometry();
  shape.setAttribute('position', new THREE.BufferAttribute(new Float32Array(spots), 3));
  shape.setAttribute('own', new THREE.BufferAttribute(new Float32Array(own), 2));
  const made = new THREE.Points(shape, new THREE.ShaderMaterial({ uniforms: { ...all, dots }, vertexShader: DOTS, fragmentShader: DOT, transparent: true, depthWrite: false }));
  Object.assign(made, { frustumCulled: false, renderOrder: 1 });
  return made;
}

// The sun in soft beams between the trees, by day and gone toward evening. Each always turns to whoever looks.
const BEAM = `
  attribute vec3 foot;
  uniform vec3 way;
  varying vec2 on;
  varying float strong;
  void main() {
    vec3 along = normalize(way + vec3(0.0, 0.35, 0.0)), from = foot, eye = cameraPosition - from;
    vec3 across = normalize(cross(along, eye));
    on = uv;
    strong = 0.6 + 0.4 * fract(foot.x * 3.7);
    gl_Position = projectionMatrix * viewMatrix * vec4(from + along * uv.y * 11.0 + across * position.x * (0.5 + uv.y * 0.9), 1.0);
  }
`;
const LIGHT = `
  uniform vec3 sunny;
  uniform float comes, lives, wet;
  varying vec2 on;
  varying float strong;
  void main() {
    float side = 1.0 - abs(on.x - 0.5) * 2.0, much = side * side * smoothstep(0.0, 0.25, on.y) * smoothstep(1.0, 0.4, on.y);
    vec3 light = sunny * 0.055 * much * strong * (0.85 + 0.15 * sin(lives * 0.4 + strong * 20.0)) * comes * (1.0 - wet);
    // Only as solid as it is bright, or it would be black where nothing but the sky is behind it.
    gl_FragColor = vec4(light, max(light.r, max(light.g, light.b)));
  }
`;
const BEAMS = [[-11.5, -7.5], [-7.2, -12.4], [-13.5, 1.5], [1.8, -13.2], [-10.2, -11.5], [11.8, -6.4], [-5.8, 12.2]];
function beams() {
  const shape = new THREE.InstancedBufferGeometry().copy(new THREE.PlaneGeometry(2.4, 1));
  shape.setAttribute('foot', new THREE.InstancedBufferAttribute(new Float32Array(BEAMS.flatMap(([x, z]) => [x + MIDDLE, GROUND, z + MIDDLE])), 3));
  shape.instanceCount = BEAMS.length;
  const made = new THREE.Mesh(shape, new THREE.ShaderMaterial({ uniforms: all, vertexShader: BEAM, fragmentShader: LIGHT, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, premultipliedAlpha: true, side: THREE.DoubleSide }));
  Object.assign(made, { frustumCulled: false, renderOrder: 1 });
  return made;
}

// ---- a place, from its file ----

// What is drawn under that name, and not under another one inside it.
function meshesOf(node) {
  const found = [], look = (one) => { for (const child of one.children) if (child.isMesh) found.push(child); else if (!child.name) look(child); };
  look(node);
  return found;
}

async function build(name) {
  const { made: group } = await readModel(`../places/${name}/${name}.glb`, false);
  group.updateMatrixWorld(true);
  const place = { group, moving: [], lamps: [], casts: [], paints: [] }, seenOf = {}, flies = [];
  const nodes = [], houses = [];
  let fire = null;
  group.traverse((node) => {
    if (node.isMesh || !node.name) return;
    nodes.push(node);
    if (kindOf(node.name) === 'house') {
      const box = new THREE.Box3().setFromObject(node);
      houses.push({ box, at: [(box.min.x + box.max.x) / 2, (box.min.z + box.max.z) / 2, box.max.y - GROUND] });
    }
  });
  const spot = new THREE.Vector3();
  for (const node of nodes) {
    const kind = kindOf(node.name), nth = (seenOf[kind] = (seenOf[kind] ?? -1) + 1);
    if (kind === 'light') {
      const [, tint, strong] = node.name.split(' ');
      place.lamps.push({ node, tint: new THREE.Color(tint), strong: parseFloat(strong), of: kindOf(node.parent.name) });
      continue;
    }
    if (kind === 'firefly') flies.push(node);
    if (kind === 'flame') fire = node;
    const glows = { value: 0 };
    if (LIVES[kind]) {
      node.userData.turn = node.rotation.clone();
      place.moving.push({ kind, node, nth, glows, stood: node.position.clone(), scale: node.scale.clone(), runs: parseFloat(node.name.split(' ')[1]) || 0 });
    }
    const holds = [kind, kindOf(node.parent?.name ?? '')].find((one) => AS_ONE.includes(one));
    const holder = holds === kind ? node : node.parent;
    for (const mesh of meshesOf(node)) {
      const { geometry, material } = mesh, many = geometry.attributes.position.count;
      const stands = GOES.includes(kind) ? every(many, [BY_ITSELF, 0, 0]) : HANGS.includes(kind) ? every(many, [MIDDLE + 8, MIDDLE, STAYS]) : holds ? every(many, [holder.getWorldPosition(spot).x, spot.z, new THREE.Box3().setFromObject(holder).max.y - GROUND]) : holding(mesh, houses);
      geometry.setAttribute('stands', new THREE.BufferAttribute(stands, 3));
      const isLamp = material.name === 'lamp';
      // What moves by itself says how much it glows. The rest of the lamps come on with the dark.
      const { paint, casts } = kind === 'water' ? paintOf(WATER, { sways: { value: 0 }, waves: { value: 0 }, line: { value: 0 } }) : paintOf(THING, {
        dye: { value: new THREE.Vector3().setFromColor(material.color) }, glow: { value: new THREE.Vector3().setFromColor(material.emissive) },
        glows: isLamp ? (LIVES[kind] && kind !== 'lantern' ? glows : lampsGlow) : { value: 0 },
        sways: { value: SWAYS[kind] ?? 0 }, waves: { value: kind === 'washing' ? 1 : 0 }, line: { value: node.getWorldPosition(spot).y },
      });
      if (kind === 'flame') paint.uniforms.glows = casts.uniforms.glows = glows;
      Object.assign(mesh, { material: paint, frustumCulled: false, castShadow: false, receiveShadow: false });
      // The far wood and the far houses would only shade each other.
      if (!isLamp && !['far', 'street', 'water', 'flame', 'eyes', 'car', 'train', 'lit', 'someone'].includes(kind)) place.casts.push([mesh, casts, paint]);
    }
  }
  place.lamps.length = Math.min(place.lamps.length, LIGHTS);
  for (const more of [dotsOf(flies, fire), name === 'forest' && beams()]) if (more) group.add(more);
  group.visible = false;
  return place;
}
const lampsGlow = { value: 0 };

// ---- its shadows ----

const eye = new THREE.OrthographicCamera(-SHADE, SHADE, SHADE, -SHADE, 1, 90);
let sheet = null, shadedFor = '', shadedAt = -1;

// The sun looks at it whenever something there or the sun itself has moved.
function castShadows(place) {
  const { x, y, z } = all.way.value, moves = weather.wind.at > 0 || place.moving.some(({ kind }) => kind === 'washing' || kind === 'lantern');
  const is = [there, ...[x, y, z].map((way) => way.toFixed(3)), ...all.toward.value.toArray().map((way) => way.toFixed(2)), comes.at.toFixed(2)].join();
  if (is === shadedFor && !(moves && lives.value - shadedAt > 0.1)) return;
  [shadedFor, shadedAt] = [is, lives.value];
  if (!sheet) {
    sheet = new THREE.WebGLRenderTarget(SHADE_DOTS, SHADE_DOTS, { depthTexture: new THREE.DepthTexture(SHADE_DOTS, SHADE_DOTS) });
    all.shade.value = sheet.depthTexture;
  }
  eye.position.set(MIDDLE + x * 45, GROUND + y * 45, MIDDLE + z * 45);
  eye.lookAt(MIDDLE, GROUND, MIDDLE);
  eye.updateMatrixWorld();
  all.shaded.value.multiplyMatrices(eye.projectionMatrix, eye.matrixWorldInverse);
  const shown = [];
  place.group.traverse((one) => { if ((one.isMesh || one.isPoints) && one.visible) shown.push(one); });
  const casting = new Set(place.casts.map(([mesh]) => mesh));
  for (const one of shown) one.visible = casting.has(one);
  for (const [mesh, casts] of place.casts) mesh.material = casts;
  // Nothing can be read that is being drawn on.
  all.shade.value = null;
  renderer.setRenderTarget(sheet);
  renderer.clear();
  renderer.render(place.group, eye);
  renderer.setRenderTarget(null);
  all.shade.value = sheet.depthTexture;
  for (const [mesh, , paint] of place.casts) mesh.material = paint;
  for (const one of shown) one.visible = true;
}

// ---- which one it is ----

const comes = eased(0, 5);
const made = {}, asked = {};
// What is there, and what is wanted: a place by its name, a colour, or nothing for only the sky.
let there = null, wanted = null, own = null, tellCome = () => {};

const nameOf = (behind) => (typeof behind === 'string' && behind in PLACES ? behind : null);

/** `come` is called when a place has been read and can be drawn. */
export function begin(come) { tellCome = come; }

// Each is read once, the first time it is wanted.
const read = (name) => (asked[name] ??= build(name).then((place) => {
  made[name] = place;
  tellCome();
}));

/** Has read what is wanted first, so it is there from the first picture on. */
export async function ready(behind) {
  if (nameOf(behind)) await read(behind);
}

export function set(behind, now = false) {
  wanted = nameOf(behind);
  own = behind?.colour ?? null;
  if (wanted) read(wanted);
  comes.to = wanted && wanted === there ? 1 : 0;
  if (now && (!wanted || made[wanted])) {
    show(wanted);
    comes.at = comes.to;
  }
}

function show(name) {
  if (there) made[there].group.visible = false;
  there = name;
  if (there) {
    scene.add(made[there].group);
    made[there].group.visible = true;
    all.ends.value = PLACES[there].ends;
    all.dapples.value = PLACES[there].dapples;
    all.from.value = PLACES[there].from;
    all.brush.value.fromArray(PLACES[there].brush);
  }
  comes.to = there ? 1 : 0;
}

export const isMoving = () => !is_there(comes) || (wanted !== there && (!wanted || !!made[wanted]));
// Something there is always moving, unless this PC is told to move as little as it can.
const calm = matchMedia('(prefers-reduced-motion: reduce)');
export const isAlive = () => !!there && !calm.matches;
// The place that is there, by its name, and all of it.
export const placeNow = () => there;
export const group = () => made[there]?.group;
// It isn't the whole window that it is drawn on this time.
export const drawnOn = (wide, high) => {
  all.screen.value.set(wide, high);
  dots.value = high / 2;
};

// Before each picture. The old one is gone before the new one comes, and it waits for that one to be read.
export function grow(dt) {
  if (wanted !== there && comes.at === 0 && (!wanted || made[wanted])) show(wanted);
  step(comes, dt);
  if (isAlive()) lives.value = (lives.value + dt) % 7200;
}

// ---- its sky ----

const [colour, other] = [new THREE.Color(), new THREE.Color()];
const toward = (hex, to, share) => `#${colour.set(hex).lerp(other.set(to), share).getHexString()}`;
let skies = null, skiesOf = null;

// The colours of the sky as the room has them, the place's or the user's own: by day, at night, as the sun goes down, and in the rain.
export function skyOf(usual) {
  const air = own ?? PLACES[there]?.air, much = own ? 1 : comes.at, night = own ? null : PLACES[there]?.night;
  if (!air || !much) return usual;
  if (skiesOf !== air + much) {
    skiesOf = air + much;
    const kinds = (is, nth) => [is, night ? toward(night, nth ? '#000000' : '#ffffff', [0.03, 0, 0.4][nth]) : toward(is, '#10142c', 0.72), toward(is, '#7d5f78', 0.3), toward(is, '#6d7c84', 0.4)];
    skies = [toward(air, '#ffffff', 0.16), air, toward(air, '#000000', 0.22)].map((is, nth) => kinds(is, nth).map((one, kind) => toward(usual[nth][kind], one, much)));
  }
  return skies;
}

const bytes = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
// Whether words over it have to be dark. The ground of a place is so light only in snow.
export const isPale = (hex) => { const [r, g, b] = bytes(hex); return there ? all.white.value * (1 - all.dark.value) > 0.5 : r * 0.3 + g * 0.59 + b * 0.11 > 0.66; };

const place_ = new THREE.Vector3(), ONE = new THREE.Vector3(1, 1, 1);

// The same light as the room's, gentler.
export function shine(colours, { sun, sky, front, dark, centre, at }) {
  if (!there) return;
  const place = made[there], { sun: tints, open, haze } = PLACES[there];
  all.comes.value = comes.at;
  all.dark.value = dark;
  all.wind.value = weather.wind.at;
  all.white.value = weather.snow.at;
  all.wet.value = weather.rain.at;
  all.sky.value.forEach((value, nth) => value.set(...bytes(colours[nth])));
  drawnOn(innerWidth * pixels.value, innerHeight * pixels.value);
  all.toward.value.set(camera.position.x - centre.x.at, camera.position.z - centre.z.at).normalize();
  all.rise.value = camera.position.y / Math.hypot(camera.position.x - centre.x.at, camera.position.z - centre.z.at);
  all.way.value.copy(sun.position).sub(sun.target.position).normalize();
  const light = (into, from, strong) => into.value.set(from.color.r, from.color.g, from.color.b).multiplyScalar(strong);
  light(all.sunny, sun, sun.intensity * 0.5);
  // The moon has no warmth to lend.
  all.sunny.value.multiply(place_.fromArray(tints).lerp(ONE, dark));
  light(all.high, sky, (sky.intensity * 0.46 + front.intensity * 0.1) * open);
  all.low.value.set(sky.groundColor.r, sky.groundColor.g, sky.groundColor.b).multiplyScalar(sky.intensity * 0.55 * open);
  // Its own haze, with some of what the sky is like just now.
  const [day, night] = haze.map(bytes);
  all.haze.value.fromArray(day.map((one, nth) => mix(mix(one, night[nth], dark), bytes(colours[1])[nth], 0.25)));
  lampsGlow.value = dark;
  for (const one of place.moving) one.glows.value = LIVES[one.kind](one, dark, at) ?? 0;
  place.group.updateMatrixWorld();
  all.lampIs.value.forEach((is, nth) => {
    const { node, tint, strong, of } = place.lamps[nth] ?? {};
    if (!node) return is.set(0, 0, 0);
    all.lampAt.value[nth].copy(node.getWorldPosition(place_));
    const burns = place.moving.find(({ kind }) => kind === of && kind !== 'lantern')?.glows.value ?? dark;
    is.set(tint.r, tint.g, tint.b).multiplyScalar(strong * 3.2 * comes.at * (of === 'flame' ? mix(0.12, 1, dark) * (1 + wave(0.31) * 0.09 + wave(0.77) * 0.07) : burns));
  });
  castShadows(place);
}
