// Day and night: a ring round the town with the sun on it and the moon across from it. Whichever is up lights the town, and as
// it gets dark the lamps come on.

import { eased, mix, smooth } from './eased.js';

const TAU = Math.PI * 2;
// Where the sun stands at noon: in front, a little to the left.
const NOON = 0.35;
const RING = 6.95, LOW = -0.95;
const LAMPS = 8;
const STEP = 1 / 12;

export const hour = eased(12, 5);
export const ring = new THREE.Group();
const [sunBall, moonBall] = [new THREE.Group(), new THREE.Group()];
const sky = new THREE.HemisphereLight('#fff4e6', '#6d6a86', 1.25);
// Lights a little whatever faces you, so nothing is dark from any side.
export const front = new THREE.DirectionalLight('#fff1e0', 1.1);
// Always as many, so three.js never has to begin again.
const lamps = Array.from({ length: LAMPS }, () => new THREE.PointLight('#ffffff', 0, 5, 1.6));
let anchors = [], glows = [];

const flat = (colour, opacity = 1) => new THREE.MeshBasicMaterial({ color: colour, transparent: opacity < 1, opacity });
const way = (at) => NOON + (at - 12) / 24 * TAU;
const colour = new THREE.Color(), other = new THREE.Color();
const between = (into, one, two, share) => into.set(one).lerp(other.set(two), share);

export function hangLights() {
  const line = (from, to, paint) => {
    const arc = new THREE.Mesh(new THREE.TorusGeometry(RING, 0.026, 8, 120, TAU / 2), paint);
    // A torus stands up, and counts from x towards y.
    arc.rotation.set(-TAU / 4, 0, way(from) - TAU / 4);
    ring.add(arc);
  };
  line(6, 18, flat('#ffe3ad', 0.7));
  line(18, 30, flat('#a9b8ec', 0.5));
  for (let at = 0; at < 24; at++) {
    const dot = new THREE.Mesh(new THREE.SphereGeometry(at % 6 ? 0.055 : 0.11, 14, 10), flat(at > 5 && at < 19 ? '#ffe3ad' : '#a9b8ec'));
    dot.position.set(Math.sin(way(at)) * RING, 0, Math.cos(way(at)) * RING);
    ring.add(dot);
  }
  const yellow = flat('#ffc94f');
  sunBall.add(new THREE.Mesh(new THREE.SphereGeometry(0.3, 32, 24), yellow));
  for (let ray = 0; ray < 10; ray++) {
    const spike = new THREE.Mesh(new THREE.ConeGeometry(0.075, 0.19, 12), yellow), turn = ray / 10 * TAU;
    spike.position.set(Math.cos(turn) * 0.45, Math.sin(turn) * 0.45, 0);
    spike.rotation.z = turn - TAU / 4;
    sunBall.add(spike);
  }
  const crescent = new THREE.Shape();
  crescent.absarc(0, 0, 0.34, 0.95, TAU - 0.95, false);
  crescent.absarc(0.19, 0, 0.277, TAU - 1.65, 1.65, true);
  const moon = new THREE.Mesh(new THREE.ExtrudeGeometry(crescent, { depth: 0.08, bevelSize: 0.025, bevelThickness: 0.025, curveSegments: 32 }), flat('#f4ecd0'));
  moon.rotation.z = 0.5;
  moonBall.add(moon);
  ring.add(sunBall, moonBall);
  scene.add(sky, front, ring, sun.target, ...lamps);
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

export function shine(centre, ground) {
  const at = (hour.at % 24 + 24) % 24, up = Math.sin((at - 6) / 24 * TAU), isDay = up > 0;
  const day = smooth(-0.12, 0.3, up), dark = 1 - smooth(-0.02, 0.32, up), red = 1 - smooth(0.12, 0.6, Math.abs(up));
  ring.position.set(centre.x.at, LOW, centre.z.at);
  for (const [ball, on] of [[sunBall, at], [moonBall, at + 12]]) {
    // A little nearer than the ring, which would show through it.
    ball.position.set(Math.sin(way(on)) * RING, 0, Math.cos(way(on)) * RING).add(near.copy(camera.position).sub(ring.position).setLength(0.4));
    ball.quaternion.copy(camera.quaternion);
    ball.scale.setScalar(ball === held() ? 1 : (ball === sunBall) === isDay ? 0.85 : 0.65);
  }
  // Low light comes from the side but never from under the town.
  const from = way(isDay ? at : at + 12), tall = mix(0.34, 1.03, Math.abs(up));
  sun.target.position.set(centre.x.at, 0, centre.z.at);
  sun.position.set(Math.sin(from) * Math.cos(tall), Math.sin(tall), Math.cos(from) * Math.cos(tall)).multiplyScalar(20).add(sun.target.position);
  const strong = smooth(0, 0.2, Math.abs(up));
  sun.intensity = strong * (isDay ? mix(2.5, 2.1, red) : 1.05);
  if (isDay) between(sun.color, '#ffe9cf', '#ff9f5e', red);
  else sun.color.set('#a9bfff');
  between(sky.color, '#7d8fd6', '#fff4e6', day).lerp(colour.set('#ffc9a0'), red * day * 0.5);
  between(sky.groundColor, '#2b2a4c', '#6d6a86', day);
  sky.intensity = mix(0.6, 1.25, day);
  between(front.color, '#8c9ae0', '#fff1e0', day);
  front.intensity = mix(0.32, 1.1, day);
  front.position.copy(camera.position);
  front.target.position.copy(sun.target.position);
  front.target.updateMatrixWorld();
  lamps.forEach((lamp, nth) => {
    const { one, tint, strong } = anchors[nth] ?? {};
    lamp.intensity = one ? strong * dark * 3.4 : 0;
    if (one) lamp.color.set(tint), one.getWorldPosition(lamp.position);
  });
  for (const paint of glows) paint.emissiveIntensity = mix(0.12, 1, dark);
  if (ground) {
    const base = between(colour, ground, '#0e1226', dark * 0.74).lerp(other.set('#5b4a86'), red * day * 0.34).clone();
    const [light, deep] = [base.clone().lerp(other.set('#ffffff'), mix(0.05, 0.13, day)), base.clone().lerp(other.set('#0c0a12'), 0.3)];
    document.body.style.background = `radial-gradient(ellipse at 50% 46%, #${light.getHexString()}, #${base.getHexString()} 48%, #${deep.getHexString()})`;
  }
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

// The sun or the moon, when the mouse is on it.
export function ballAt(x, y) {
  const near = [sunBall, moonBall].find((ball) => {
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
