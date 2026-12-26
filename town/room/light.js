// Day and night: a thin ring round the town with the sun on it and the moon across from it. Whichever is up lights the town, and
// as it gets dark the lamps and the stars come on.

import * as behind from './behind.js';
import { eased, mix, smooth } from './eased.js';
import { COLOURED, ribbon, shapeOf, THIN, thickness } from './thin.js';
import { over, pixels } from './weather.js';

const TAU = Math.PI * 2;
// Where the sun stands at noon: in front, a little to the left.
const NOON = 0.35;
const RING = 6.95, LOW = -0.95;
const LAMPS = 8;
const STEP = 1 / 12;
// How far the light round the sun and the moon reaches.
const HALO = 0.6;

export const hour = eased(12, 5);
export const ring = new THREE.Group();
const [sunBall, moonBall] = [new THREE.Group(), new THREE.Group()];
const sky = new THREE.HemisphereLight('#fff4e6', '#6d6a86', 1.25);
// Lights a little whatever faces you, so nothing is dark from any side.
export const front = new THREE.DirectionalLight('#fff1e0', 1.1);
// Always as many, so three.js never has to begin again.
const lamps = Array.from({ length: LAMPS }, () => new THREE.PointLight('#ffffff', 0, 5, 1.6));
let anchors = [], glows = [];

// In the middle, round it, and at the corners: by day, at night, as the sun goes down, and in the rain.
const SKY = [['#5d9399', '#2b3c69', '#8c7693', '#667f88'], ['#437379', '#1d2a4d', '#645a80', '#4c636c'], ['#2f565d', '#121a34', '#443f63', '#384b54']];

const flat = (colour, opacity = 1) => new THREE.MeshBasicMaterial({ color: colour, transparent: opacity < 1, opacity });
const way = (at) => NOON + (at - 12) / 24 * TAU;
const colour = new THREE.Color(), other = new THREE.Color();
const between = (into, one, two, share) => into.set(one).lerp(other.set(two), share);

// Soft light round whatever it hangs on.
function halo(tint, strong) {
  const sheet = Object.assign(document.createElement('canvas'), { width: 128, height: 128 }), ink = sheet.getContext('2d');
  const fall = ink.createRadialGradient(64, 64, 18, 64, 64, 64);
  for (const [at, shows] of [[0, 1], [0.35, 0.42], [0.7, 0.1], [1, 0]]) fall.addColorStop(at, `rgba(255,255,255,${shows * strong})`);
  ink.fillStyle = fall;
  ink.fillRect(0, 0, 128, 128);
  const soft = new THREE.Sprite(new THREE.SpriteMaterial({ map: new THREE.CanvasTexture(sheet), color: tint, transparent: true, depthWrite: false }));
  soft.scale.setScalar(HALO * 2);
  soft.renderOrder = 2;
  return soft;
}

const line_colour = { value: new THREE.Color('#fbf3df') };
function hangRing() {
  const many = 240, [here, there, side] = [[], [], []];
  const at = (k) => [Math.sin(k / many * TAU) * RING, 0, Math.cos(k / many * TAU) * RING];
  for (let k = 0; k < many; k++) for (const one of [1, -1]) here.push(...at(k)), there.push(...at(k + 1)), side.push(one);
  const paint = new THREE.ShaderMaterial({
    uniforms: { ...thickness, colour: line_colour },
    vertexShader: `${THIN}
      attribute vec3 there;
      attribute float side;
      varying float shows;
      void main() {
        shows = 0.42;
        gl_Position = thin((modelMatrix * vec4(position, 1.0)).xyz, (modelMatrix * vec4(there, 1.0)).xyz, side, 1.4);
      }`,
    fragmentShader: COLOURED, transparent: true, depthWrite: false, side: THREE.DoubleSide,
  });
  const line = new THREE.Mesh(shapeOf([['position', 3, here], ['there', 3, there], ['side', 1, side]], ribbon(many, true)), paint);
  Object.assign(line, { frustumCulled: false, renderOrder: 2 });
  ring.add(line);
}

// All round, and as far away as the camera, so they turn with the room and never come nearer.
export const stars = new THREE.Group();
const starry = { shows: { value: 0 } };
function hangStars() {
  const [spots, sizes] = [[], []];
  let last = 5;
  const some = () => (last = last * 48271 % 2147483647) / 2147483647;
  for (let k = 0; k < 2600; k++) {
    const up = some() * 2 - 1, way = some() * TAU, out = Math.sqrt(1 - up * up);
    spots.push(Math.cos(way) * out * 90, up * 90, Math.sin(way) * out * 90);
    sizes.push(some() < 0.1 ? 3.4 : 1.4 + some() * 0.9);
  }
  const paint = new THREE.ShaderMaterial({
    uniforms: { ...starry, pixels }, transparent: true, depthWrite: false,
    vertexShader: `
      attribute float across;
      uniform float pixels;
      void main() {
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        gl_PointSize = across * pixels;
      }`,
    fragmentShader: `
      uniform float shows;
      void main() { gl_FragColor = vec4(1.0, 0.97, 0.88, shows * smoothstep(0.5, 0.25, length(gl_PointCoord - 0.5))); }`,
  });
  const all = new THREE.Points(shapeOf([['position', 3, spots], ['across', 1, sizes]], null), paint);
  Object.assign(all, { frustumCulled: false, renderOrder: -2 });
  stars.add(all);
}

export function hangLights() {
  hangRing();
  hangStars();
  sunBall.add(new THREE.Mesh(new THREE.SphereGeometry(0.27, 40, 28), flat('#ffe49a')), halo('#ffd98a', 0.85));
  // A thin moon, and the rest of it only just there.
  const crescent = new THREE.Shape();
  crescent.absarc(0, 0, 0.25, 0.9, TAU - 0.9, false);
  crescent.absarc(0.155, 0, 0.196, TAU - 1.571, 1.571, true);
  const [thin, rest] = [new THREE.Mesh(new THREE.ShapeGeometry(crescent, 40), flat('#fdf6e2')), new THREE.Mesh(new THREE.CircleGeometry(0.245, 48), flat('#46568c', 0.55))];
  thin.rotation.z = 0.5;
  [thin.position.z, thin.renderOrder, rest.renderOrder] = [0.01, 4, 3];
  thin.material.transparent = true;
  moonBall.add(thin, rest, halo('#a9bdf5', 0.6));
  ring.add(sunBall, moonBall);
  scene.add(sky, front, ring, stars, sun.target, ...lamps);
  Object.assign(sun.shadow, { radius: 5, bias: -0.0004, normalBias: 0.02 });
}

// What of the models gives light once it is dark.
export function useLamps(parts, paints) {
  anchors = [];
  for (const part of parts) part.traverse((one) => {
    const [is, tint, strong] = one.name.split(' ');
    if (is === 'light') anchors.push({ one, tint, strong: parseFloat(strong) });
  });
  glows = paints.filter((paint) => paint.name === 'lamp');
}

const near = new THREE.Vector3();
// The colours of the sky as it was painted last: in the middle, round it, and at the corners.
export let painted = [];

export const now = () => (hour.at % 24 + 24) % 24;
const height = (at) => Math.sin((at - 6) / 24 * TAU);
export const daylight = (at = now()) => smooth(-0.12, 0.3, height(at));

export function shine(centre) {
  const at = now(), up = height(at), isDay = up > 0;
  const day = daylight(at), dark = 1 - smooth(-0.02, 0.32, up), red = 1 - smooth(0.12, 0.6, Math.abs(up)), grey = over();
  ring.position.set(centre.x.at, LOW, centre.z.at);
  for (const [ball, on] of [[sunBall, at], [moonBall, at + 12]]) {
    // A little nearer than the ring, which would show through it.
    ball.position.set(Math.sin(way(on)) * RING, 0, Math.cos(way(on)) * RING).add(near.copy(camera.position).sub(ring.position).setLength(0.4));
    ball.quaternion.copy(camera.quaternion);
    ball.scale.setScalar(ball === held() ? 1 : (ball === sunBall) === isDay ? 1 : 0.8);
  }
  // Low light comes from the side but never from under the town.
  const from = way(isDay ? at : at + 12), tall = mix(0.34, 1.03, Math.abs(up));
  sun.target.position.set(centre.x.at, 0, centre.z.at);
  sun.position.set(Math.sin(from) * Math.cos(tall), Math.sin(tall), Math.cos(from) * Math.cos(tall)).multiplyScalar(20).add(sun.target.position);
  // With rain or snow the light dims a little, and comes less from one side.
  sun.intensity = smooth(0, 0.2, Math.abs(up)) * (isDay ? mix(2.5, 2.1, red) : 1.05) * (1 - grey * 0.5);
  if (isDay) between(sun.color, '#ffe9cf', '#ff9f5e', red);
  else sun.color.set('#a9bfff');
  between(sky.color, '#7d8fd6', '#fff4e6', day).lerp(colour.set('#ffc9a0'), red * day * 0.5);
  between(sky.groundColor, '#2b2a4c', '#6d6a86', day);
  sky.intensity = mix(0.6, 1.25, day) * (1 - grey * 0.08);
  between(front.color, '#8c9ae0', '#fff1e0', day);
  front.intensity = mix(0.32, 1.1, day) * (1 - grey * 0.18);
  front.position.copy(camera.position);
  front.target.position.copy(sun.target.position);
  front.target.updateMatrixWorld();
  lamps.forEach((lamp, nth) => {
    const { one, tint, strong } = anchors[nth] ?? {};
    lamp.intensity = one ? strong * dark * 3.4 : 0;
    if (one) lamp.color.set(tint), one.getWorldPosition(lamp.position);
  });
  for (const paint of glows) paint.emissiveIntensity = mix(0.12, 1, dark);
  stars.position.copy(camera.position);
  starry.shows.value = 0.85 * smooth(0.45, 1, dark) * (1 - grey * 0.9);
  stars.visible = starry.shows.value > 0;
  // Its own sky, the same whatever the wallpaper is: teal by day, blue at night.
  const colours = behind.skyOf(SKY).map(([light, night, low, wet]) => {
    const now = between(colour, night, light, day).lerp(other.set(low), red * 0.42);
    return `#${now.lerp(other.set(wet), grey * mix(0.25, 0.6, day)).getHexString()}`;
  });
  painted = colours;
  behind.shine(colours, { sun, sky, front, dark, centre, at });
  // On a light colour of the user's own the line and the hour are dark.
  const isPale = behind.isPale(colours[0]);
  line_colour.value.set(isPale ? '#3a3340' : '#fbf3df');
  document.body.classList.toggle('pale', isPale);
  document.body.style.background = `radial-gradient(ellipse at 50% 46%, ${colours[0]}, ${colours[1]} 52%, ${colours[2]})`;
  return at;
}

// ---- taking hold of it ----

let grip = null;
const held = () => (grip === null ? null : grip ? moonBall : sunBall);
const dot = new THREE.Vector3();

export function onScreen(ball) {
  ball.getWorldPosition(dot).project(camera);
  return [(dot.x + 1) / 2 * innerWidth, (1 - dot.y) / 2 * innerHeight];
}

// The one that is up, and the other.
export const balls = () => (height(now()) > 0 ? [sunBall, moonBall] : [moonBall, sunBall]);
// How far the light round it reaches on the screen.
export const reach = (ball) => HALO * ball.scale.x * innerHeight / 2 / Math.tan(camera.fov * Math.PI / 360) / camera.position.distanceTo(ball.getWorldPosition(dot));

// The sun or the moon, when the mouse is on it.
export function ballAt(x, y) {
  const near = balls().find((ball) => {
    const [bx, by] = onScreen(ball);
    return Math.hypot(bx - x, by - y) < 26;
  });
  return near ?? null;
}

export function takeBall(ball) {
  grip = ball === null ? null : ball === sunBall ? 0 : 12;
}

const level = new THREE.Plane(new THREE.Vector3(0, 1, 0), -LOW);

export function dragBall(ray) {
  const on = ray.intersectPlane(level, dot);
  if (!on) return;
  const turn = (Math.atan2(on.x - ring.position.x, on.z - ring.position.z) - NOON) / TAU * 24 + 12 - grip;
  goTo(Math.round(turn / STEP) * STEP);
  hour.at = hour.to;
}

// The short way round.
export function goTo(at) {
  const apart = ((at - hour.at + 12) % 24 + 24) % 24 - 12;
  hour.to = hour.at + apart;
}

export const nowIs = (now) => now.getHours() + now.getMinutes() / 60;
