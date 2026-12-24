// Home in 3D, made with Fuse. Happy Mask shows this page under its window, tells it where the mouse is, and is told what was
// clicked. It draws only while something moves.

import { drawToday, turnHands } from './live.js';
import { readModels } from './models.js';

const TILE = 3.2;
const FLOOR = -1.7;
const HIGH = 2.15;
// Three tiles round a corner, which leaves the front open for the ones to come.
const TILES = { desk: [0, 0], television: [1, 0], 'record-player': [0, 1] };
// On two walls that aren't there, always the two at the back.
const HANGING = { clock: 'left', calendar: 'right' };
// How far it reaches from its middle, across and up.
const REACH = [4.75, 3.8];
const CLICK = 5;
const QUARTER = Math.PI / 2;

const bridge = window.chrome?.webview;
const say = (words) => (bridge ? bridge.postMessage(JSON.stringify(words)) : console.log(words));
addEventListener('error', (event) => say({ says: 'broke', why: String(event.message) }));
addEventListener('unhandledrejection', (event) => say({ says: 'broke', why: String(event.reason) }));

const parts = await readModels('town.glb');
const walls = new THREE.Group();
// Lights a little whatever faces you, so nothing is dark from any side.
const front = new THREE.DirectionalLight('#fff1e0', 1.1);
const told = { free: null, covered: false };
const mouse = { x: 0, y: 0, here: false, held: false, dragged: 0 };
// What is under the mouse, and what Happy Mask was last told of that.
let over = null, named = null;

// Each goes to where it should be by itself.
const eased = (at, speed) => ({ at, to: at, speed });
const yaw = eased(QUARTER / 2, 16), pitch = eased(0.56, 16), zoom = eased(1, 12), middle = eased(innerWidth / 2, 9), width = eased(innerWidth, 9);
const turned = eased(0, 7), rises = eased(0, 4.5);
const lifts = {};
let spin = 0, quarter = 0;

const all = () => [yaw, pitch, zoom, middle, width, turned, rises, ...Object.values(lifts)];
function step(value, dt) {
  const left = value.to - value.at;
  value.at = Math.abs(left) < 0.0004 ? value.to : value.at + left * (1 - Math.exp(-value.speed * dt));
}

// ---- drawing, and resting ----

let loop = null, runs = true, woke = true, drawn = 0;
let gaps = [], last = 0;

function wake() {
  if (runs || told.covered || !loop) return;
  runs = woke = true;
  last = 0;
  loop.start();
  say({ says: 'rests', on: false });
}

function rest() {
  if (!runs) return;
  runs = false;
  loop.stop();
  tellPace();
  say({ says: 'rests', on: true });
}

function count() {
  const now = performance.now();
  if (last) gaps.push(now - last);
  last = now;
  if (gaps.length >= 288) tellPace();
}

function tellPace() {
  if (gaps.length >= 60) {
    gaps.sort((a, b) => a - b);
    const at = (share) => gaps[Math.floor((gaps.length - 1) * share)].toFixed(1);
    const long = gaps.reduce((sum, gap) => sum + gap, 0);
    say({ says: 'pace', words: `${(gaps.length * 1000 / long).toFixed(0)} a second, middle ${at(0.5)} ms, 95% within ${at(0.95)}, longest ${at(1)}` });
  }
  gaps = [];
}

// ---- the camera ----

function place() {
  const high = innerHeight, tan = Math.tan(camera.fov * Math.PI / 360);
  const each = Math.max(REACH[0] / width.at, REACH[1] / (high - 60)) * 2;
  const far = each * high / 2 / tan * zoom.at;
  const flat = Math.cos(pitch.at) * far;
  camera.position.set(Math.sin(yaw.at) * flat, Math.sin(pitch.at) * far + 0.35, Math.cos(yaw.at) * flat);
  camera.lookAt(0, 0.35, 0);
  camera.setViewOffset(innerWidth, high, innerWidth / 2 - middle.at, -high * 0.1, innerWidth, high);
  camera.updateMatrixWorld();
  front.position.copy(camera.position);
}

// Where it is on the screen.
function extent(part) {
  const box = parts[part].userData.box, dot = new THREE.Vector3();
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let corner = 0; corner < 8; corner++) {
    dot.set(corner & 1 ? box.max.x : box.min.x, corner & 2 ? box.max.y : box.min.y, corner & 4 ? box.max.z : box.min.z);
    dot.applyMatrix4(parts[part].matrixWorld).project(camera);
    const x = (dot.x + 1) / 2 * innerWidth, y = (1 - dot.y) / 2 * innerHeight;
    [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
  }
  return { x: left, y: top, w: right - left, h: bottom - top };
}

function look() {
  if (!mouse.here || mouse.held) over = null;
  else {
    pointer.set(mouse.x / innerWidth * 2 - 1, -(mouse.y / innerHeight) * 2 + 1);
    let hit = pick(Object.values(parts))?.object ?? null;
    while (hit && !hit.userData.part) hit = hit.parent;
    over = hit?.userData.part ?? null;
  }
  for (const [part, lift] of Object.entries(lifts)) lift.to = part === over ? 0.14 : 0;
}

function tellName() {
  const at = over && extent(over);
  const now = at ? `${over} ${at.x.toFixed(0)} ${at.y.toFixed(0)}` : null;
  if (now === named) return;
  named = now;
  say({ says: 'over', part: over, x: at ? at.x + at.w / 2 : 0, y: at ? at.y + at.h : 0 });
}

// ---- what Happy Mask tells it ----

function hear(words) {
  if (words.mouse) feel(words.mouse, words.x, words.y);
  if (words.wheel) zoom.to = Math.min(1.5, Math.max(0.55, zoom.to * Math.exp(-words.wheel * 0.0016)));
  if (words.ground) {
    const ground = new THREE.Color(words.ground), light = ground.clone().lerp(new THREE.Color('#ffffff'), 0.13), dark = ground.clone().lerp(new THREE.Color('#0c0a12'), 0.3);
    document.body.style.background = `radial-gradient(ellipse at 50% 46%, #${light.getHexString()}, #${ground.getHexString()} 48%, #${dark.getHexString()})`;
  }
  if (words.free !== undefined) {
    const first = told.free === null;
    Object.assign(told, { free: words.free, covered: words.covered });
    [middle.to, width.to] = [words.free / 2, words.free];
    if (first) [middle.at, width.at] = [middle.to, width.to];
    if (told.covered) return rest();
  }
  wake();
}

function feel(what, x, y) {
  if (what === 'away') {
    mouse.here = false;
    return;
  }
  const [dx, dy] = [x - mouse.x, y - mouse.y];
  Object.assign(mouse, { x, y, here: true });
  if (what === 'press') {
    Object.assign(mouse, { held: true, dragged: 0, on: over });
    spin = 0;
  } else if (what === 'drag' && mouse.held) {
    mouse.dragged += Math.hypot(dx, dy);
    yaw.to -= dx * 0.0075;
    pitch.to = Math.min(1.25, Math.max(0.16, pitch.to + dy * 0.005));
    mouse.turned = { by: -dx * 0.0075, at: performance.now() };
  } else if (what === 'release' && mouse.held) {
    mouse.held = false;
    if (mouse.dragged < CLICK) {
      if (mouse.on) say({ says: 'open', part: mouse.on, ...extent(mouse.on) });
    } else if (performance.now() - mouse.turned.at < 60) {
      // Let go while turning, it turns on a little.
      yaw.to += Math.max(-0.9, Math.min(0.9, mouse.turned.by * 9));
    }
  } else {
    mouse.held = false;
  }
}

bridge?.addEventListener('message', (event) => hear(event.data));
document.addEventListener('visibilitychange', () => { if (!document.hidden) wake(); });

function everyMinute() {
  const now = new Date();
  turnHands(parts.clock, now);
  drawToday(parts.calendar, now);
  wake();
  setTimeout(everyMinute, 60_050 - (now.getSeconds() * 1000 + now.getMilliseconds()));
}

// ---- the page ----

Fuse.setup({ name: 'town', alpha: true, fog: false, skyLight: false, camera: { fov: 24, near: 1, far: 120 }, shadowMap: 2048, shadowArea: 6 });

Fuse.start({
  build() {
    // Fuse draws all the time. Until it can rest by itself, three.js' own loop is stopped and started here.
    const run = renderer.setAnimationLoop.bind(renderer);
    renderer.setAnimationLoop = (frame) => {
      // Stopped from inside a frame, three.js asks for one more afterwards and never stops.
      loop = { start: () => run(frame), stop: () => queueMicrotask(() => { if (!runs) run(null); }) };
      run(frame);
    };

    scene.add(new THREE.HemisphereLight('#fff4e6', '#6d6a86', 1.25));
    sun.color.set('#ffe9cf');
    sun.intensity = 2.5;
    sun.position.set(2, 9, 5.5);
    sun.shadow.radius = 5;
    sun.shadow.bias = -0.0004;
    sun.shadow.normalBias = 0.02;
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(60, 60), new THREE.ShadowMaterial({ color: '#0b0a18', opacity: 0.3 }));
    floor.rotation.x = -QUARTER;
    floor.position.y = FLOOR;
    floor.receiveShadow = true;
    scene.add(floor, walls, front);

    const add = (part, to) => {
      const made = parts[part];
      made.userData.part = part;
      made.traverse((mesh) => { mesh.castShadow = mesh.receiveShadow = !!mesh.isMesh; });
      made.userData.box = new THREE.Box3().setFromObject(made);
      lifts[part] = eased(0, 14);
      to.add(made);
      return made;
    };
    for (const [part, [across, along]] of Object.entries(TILES)) add(part, scene).position.set((across - 0.5) * TILE, 0, (along - 0.5) * TILE);
    for (const [part, side] of Object.entries(HANGING)) {
      const made = add(part, walls), back = -TILE - 0.35;
      made.position.set(side === 'left' ? back : 0.1, HIGH, side === 'left' ? 0.1 : back);
      made.rotation.y = side === 'left' ? QUARTER : 0;
    }
    rises.to = 1;
    everyMinute();
  },
  reset() {},
  update() {},
  resized() {
    renderer.setClearColor(0, 0);
    if (told.free === null) [middle.at, middle.to, width.at, width.to] = [innerWidth / 2, innerWidth / 2, innerWidth, innerWidth];
    wake();
  },
  draw(dt) {
    if (woke) dt = Math.min(dt, 1 / 60);
    woke = false;
    count();
    // The two walls go round once the camera is well past a corner.
    const past = (yaw.to - QUARTER / 2) / QUARTER;
    if (Math.abs(past - quarter) > 0.58) quarter = Math.round(past);
    turned.to = quarter * QUARTER;
    for (const value of all()) step(value, dt);
    walls.rotation.y = turned.at;
    Object.keys(parts).forEach((part, nth) => {
      const come = Math.min(1, Math.max(0, rises.at * 1.6 - nth * 0.12)), low = (1 - come) ** 2;
      parts[part].position.y = (part in HANGING ? HIGH : 0) + lifts[part].at - low * 1.6;
      parts[part].scale.setScalar(Math.max(0.001, 1 - low * 0.5));
    });
    place();
    look();
    tellName();
    if (++drawn === 3) say({ says: 'drew' });
    if (drawn > 3 && !mouse.held && all().every((value) => value.at === value.to)) rest();
  },
});
