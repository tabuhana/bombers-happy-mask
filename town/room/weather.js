// What falls and what blows. All of it moves on the graphics card; here is only how much of it there is, and how far it has come.

import { eased, is_there, step } from './eased.js';
import { COLOURED, ribbon, shapeOf, THIN, thickness } from './thin.js';

export const sky = { rain: eased(0, 3), snow: eased(0, 3), wind: eased(0, 2.2) };
// It lies round the middle of the town, a little higher.
const BOX = new THREE.Vector3(32, 18, 32), LIFT = 2.6;
// Those that fall quicker do so by tenths, so all are where they began after ten boxes, and the numbers never grow large.
const AGAIN = 10;

const middle = { value: new THREE.Vector3() };
export const seconds = { value: 0 };
const things = [];
export const pixels = { value: 1 };

export const isMoving = () => Object.values(sky).some((value) => value.at > 0 || value.to > 0);
export const isChanging = () => !Object.values(sky).every(is_there);
// How much of the light it takes, and of the sky.
export const over = () => Math.max(sky.rain.at, sky.snow.at);

// `much` and `wind` are from 0 to 1. An older window says only whether there is any wind.
export function set(falls, wind, much = 1) {
  sky.rain.to = falls === 'rain' ? much : 0;
  sky.snow.to = falls === 'snow' ? much : 0;
  sky.wind.to = Number(wind);
}

const AT = `
  uniform vec3 middle, drift, box;
  uniform float level, seconds, pixels;
  varying float shows;
  // Where one is that began there. Near the ends of the box it can't be seen, so none comes out of nothing.
  vec3 fallen(vec3 began, float quick) {
    vec3 at = fract(began + drift * quick);
    vec3 ends = smoothstep(0.0, 0.1, at) * smoothstep(1.0, 0.9, at);
    shows = level * ends.x * ends.y * ends.z;
    return middle + (at - 0.5) * box;
  }
`;

const PAINTS = {
  rain: ['#e6f0f5', `
    attribute vec2 which;
    attribute float quick;
    uniform vec3 speed;
    void main() {
      vec3 low = fallen(position, quick), high = low - normalize(speed) * (0.42 + quick * 0.3);
      shows *= 0.36 * mix(1.0, 0.25, which.x);
      gl_Position = which.x < 0.5 ? thin(low, high, which.y, 1.3) : thin(high, low, -which.y, 1.3);
    }`],
  snow: ['#ffffff', `
    attribute float quick;
    void main() {
      vec3 at = fallen(position, quick);
      float sways = seconds * 1.2 + position.x * 50.0;
      vec4 seen = viewMatrix * vec4(at + vec3(sin(sways), 0.0, cos(sways * 0.8)) * 0.22, 1.0);
      gl_Position = projectionMatrix * seen;
      shows *= 0.92;
      gl_PointSize = max(2.0, (0.05 + quick * 0.045) * projectionMatrix[1][1] * size.y * 0.5 * pixels / -seen.z);
    }`, `
    uniform vec3 colour;
    varying float shows;
    void main() {
      gl_FragColor = vec4(colour, shows * smoothstep(0.5, 0.32, length(gl_PointCoord - 0.5)));
      #include <colorspace_fragment>
    }`],
  leaves: ['#ffffff', `
    attribute vec2 which;
    attribute float quick;
    attribute vec3 tint;
    varying vec3 tinted;
    void main() {
      vec3 at = fallen(position, quick);
      float turn = seconds * (1.6 + quick) + position.x * 40.0, tips = seconds * 2.3 + position.z * 40.0;
      at.y += sin(seconds * 1.1 + position.x * 30.0) * 0.5;
      vec3 along = vec3(cos(turn), sin(tips) * 0.6, sin(turn)), across = normalize(cross(along, vec3(0.3, 1.0, cos(tips))));
      at += normalize(along) * which.x * 0.15 + across * which.y * 0.062;
      tinted = tint;
      gl_Position = projectionMatrix * viewMatrix * vec4(at, 1.0);
    }`, `
    varying vec3 tinted;
    varying float shows;
    uniform vec3 colour;
    void main() {
      gl_FragColor = vec4(tinted * colour, min(1.0, shows * 1.4));
      #include <colorspace_fragment>
    }`],
  // Long light strokes, each seen only while it passes.
  gusts: ['#f4f8fa', `
    attribute vec2 which;
    attribute float quick;
    vec3 path(vec3 from, float along) {
      return from + vec3(1.0, 0.0, 0.32) * along * 5.0 + vec3(0.0, sin(along * 5.0 + position.x * 20.0) * 0.22, 0.0);
    }
    void main() {
      vec3 from = middle + (fract(position + vec3(0.0, floor(seconds * 0.22 + quick * 7.0) * 0.37, 0.0)) - 0.5) * box * vec3(0.55, 0.45, 0.55);
      float passes = fract(seconds * 0.22 + quick * 7.0) * 2.6 - 0.8;
      shows = level * 0.4 * smoothstep(0.55, 0.0, abs(which.x - passes)) * smoothstep(0.0, 0.15, which.x) * smoothstep(1.0, 0.85, which.x);
      gl_Position = thin(path(from, which.x), path(from, which.x + 0.02), which.y, 1.6);
    }`],
};

const colourOf = (hex) => new THREE.Color(hex);

function add(name, shape, of, falls, more = {}) {
  const [colour, vertex, fragment = COLOURED] = PAINTS[name], own = { colour: { value: colourOf(colour) }, level: { value: 0 }, drift: { value: new THREE.Vector3() }, speed: { value: new THREE.Vector3() } };
  const paint = new THREE.ShaderMaterial({
    uniforms: { ...own, ...thickness, middle, seconds, pixels, box: { value: BOX } }, vertexShader: THIN + AT + vertex, fragmentShader: fragment,
    transparent: true, depthWrite: false, side: THREE.DoubleSide,
  });
  const mesh = shape.index ? new THREE.Mesh(shape, paint) : new THREE.Points(shape, paint);
  Object.assign(mesh, { frustumCulled: false, renderOrder: 5, visible: false });
  scene.add(mesh);
  things.push({ mesh, of, falls, ...own, ...more });
}

// Always the same ones, so two pictures of it can be compared.
let last = 11;
const some = () => (last = last * 48271 % 2147483647) / 2147483647;
const quickness = () => 0.8 + Math.floor(some() * 5) / 10;

function each(many, corners, more = () => []) {
  const [positions, which, quick, others, index] = [[], [], [], [], []];
  for (let k = 0; k < many; k++) {
    const at = [some(), some(), some()], fast = quickness(), extra = more();
    for (const corner of corners) positions.push(...at), which.push(...corner), quick.push(fast), others.push(...extra);
    for (const nth of [0, 1, 2, 2, 1, 3]) index.push(k * 4 + nth);
  }
  return [[['position', 3, positions], ['which', 2, which], ['quick', 1, quick], ...(others.length ? [['tint', 3, others]] : [])], index];
}

const LEAVES = ['#8fbf6a', '#b7c65a', '#e0a24f', '#f0a9a0'];

export function hangWeather() {
  add('rain', shapeOf(...each(620, [[0, 1], [0, -1], [1, 1], [1, -1]])), sky.rain, (wind) => [wind * 4.2, -12.5, wind * 1.3]);
  const flakes = shapeOf([['position', 3, Array.from({ length: 1000 * 3 }, some)], ['quick', 1, Array.from({ length: 1000 }, quickness)]], null);
  add('snow', flakes, sky.snow, (wind) => [wind * 2.6, -1.25 - wind * 0.5, wind * 0.8]);
  const leaf = () => colourOf(LEAVES[Math.floor(some() * LEAVES.length)]).toArray();
  add('leaves', shapeOf(...each(46, [[-1, 0], [0, 1], [0, -1], [1, 0]], leaf)), sky.wind, () => [3.4, -0.5, 1.1], { isLit: true });
  const [spots, which, quick, index] = [[], [], [], []], long = 26;
  for (let k = 0; k < 9; k++) {
    const at = [some(), some(), some()], when = some();
    for (let j = 0; j < long; j++) for (const side of [1, -1]) spots.push(...at), which.push(j / (long - 1), side), quick.push(when);
    index.push(...ribbon(long).map((corner) => corner + k * long * 2));
  }
  add('gusts', shapeOf([['position', 3, spots], ['which', 2, which], ['quick', 1, quick]], index), sky.wind, () => [0, 0, 0]);
}

const goes = new THREE.Vector3();

// Before each picture. `day` is how light it is, from 0 to 1.
export function blow(dt, centre, day) {
  for (const value of Object.values(sky)) step(value, dt);
  if (isMoving()) seconds.value = (seconds.value + dt) % 3600;
  middle.value.set(centre.x.at, LIFT, centre.z.at);
  thickness.size.value.set(innerWidth, innerHeight);
  pixels.value = renderer.getPixelRatio();
  // It comes and goes a little.
  const gust = sky.wind.at * (0.85 + 0.15 * Math.sin(seconds.value * 0.9));
  for (const { mesh, level, drift, speed, colour, of, falls, isLit } of things) {
    mesh.visible = of.at > 0;
    if (!mesh.visible) continue;
    level.value = of.at * (0.72 + 0.28 * day);
    speed.value.set(...falls(gust));
    goes.copy(speed.value).multiplyScalar(dt).divide(BOX);
    for (const way of ['x', 'y', 'z']) drift.value[way] = ((drift.value[way] + goes[way]) % AGAIN + AGAIN) % AGAIN;
    if (isLit) colour.value.setScalar(0.3 + 0.7 * day);
  }
}
