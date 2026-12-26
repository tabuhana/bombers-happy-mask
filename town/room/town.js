// Home in 3D, made with Fuse. Happy Mask shows this page under its window, tells it where everything stands and where the mouse
// is, and is told what was clicked and what was moved. It draws only while something moves.

import * as behind from './behind.js';
import { eased, is_there, mix, smooth, step } from './eased.js';
import * as flight from './flight.js';
import * as light from './light.js';
import { drawSky, drawToday, turnHands } from './live.js';
import { readLook, readModel, touches } from './models.js';
import * as places from './places.js';
import * as view from './view.js';
import * as weather from './weather.js';

const FLOOR = -1.7;
// How far it reaches from its middle, across and up.
const REACH = [7.0, 5.85];
// The height it is looked at.
const EYES = -0.42;
const CLICK = 5;
const QUARTER = Math.PI / 2;
// What a look doesn't have is taken from this one.
const WHOLE = 'cosy';

const bridge = window.chrome?.webview;
const say = (words) => (bridge ? bridge.postMessage(JSON.stringify(words)) : console.log(words));
addEventListener('error', (event) => say({ says: 'broke', why: String(event.message) }));
addEventListener('unhandledrejection', (event) => say({ says: 'broke', why: String(event.reason) }));

const { parts } = places;
// `views`: the window has a use for pictures of what is behind the room.
const told = { free: null, covered: false, arranging: false, views: false };
const mouse = { x: 0, y: 0, here: false, held: false, dragged: 0, grip: null };
// What is under the mouse, and what Happy Mask was last told of that.
let over = null, ball = null, named = null;
// Which look is worn, and the hour that is held, or none while it is live.
let look = null, holds = null, next = null;

// How it is looked at to begin with.
const FRONT = [QUARTER / 2, 0.56, 1];
// Left alone for so many milliseconds it goes back to that, in so many seconds.
const ALONE = 15_000, GLIDES = 4.5;

const yaw = eased(FRONT[0], 16), pitch = eased(FRONT[1], 16), zoom = eased(FRONT[2], 12), middle = eased(innerWidth / 2, 9), width = eased(innerWidth, 9);
const rises = eased(0, 4.5);

const sights = [yaw, pitch, zoom, middle, width];
const things = () => [rises, light.hour, ...places.moving()];

// ---- drawing, and resting ----

let loop = null, runs = true, woke = true, drawn = 0;
// Only the weather moves, which needs no more pictures than this many milliseconds apart.
let isCalm = false, isAtRest = false, before = 0;
// What Happy Mask was last told is behind the room.
let came;
const CALM = 11;
// And what lives behind the room even fewer.
const SLOW = 32;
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

// ---- looks ----

const read = {};
async function modelsOf(name) {
  const [has, whole] = await Promise.all([readLook(name), readLook(WHOLE)]);
  const from = (part) => (has.parts.includes(part) ? name : WHOLE);
  const each = whole.parts.map(async (part) => [part, await (read[`${from(part)}/${part}`] ??= readModel(`../looks/${from(part)}/${part}.glb`))]);
  const models = Object.fromEntries(await Promise.all(each));
  // Where the television's glass is goes with whoever made it.
  models.television.glass = (has.parts.includes('television') ? has : whole).glass;
  return models;
}

function wear(models) {
  for (const [part, { made, body }] of Object.entries(models)) {
    parts[part].clear();
    parts[part].add(made);
    parts[part].userData.body = body;
  }
  flight.hang(parts.television, models.television.glass);
  light.useLamps(Object.values(parts), Object.values(models).flatMap(({ paints }) => paints));
  showNow();
}

// The old ones go, then the new ones come.
async function change(name) {
  look = name;
  const models = await modelsOf(name);
  if (look !== name) return;
  next = models;
  Object.assign(rises, { to: 0, speed: 14 });
  wake();
}

// ---- the camera ----

function place() {
  const high = innerHeight, tan = Math.tan(camera.fov * Math.PI / 360), { x, z } = places.centre;
  const each = Math.max(REACH[0] / width.at, REACH[1] / (high - 100)) * 2;
  const far = each * high / 2 / tan * zoom.at;
  const flat = Math.cos(pitch.at) * far;
  camera.position.set(x.at + Math.sin(yaw.at) * flat, Math.sin(pitch.at) * far + EYES, z.at + Math.cos(yaw.at) * flat);
  camera.lookAt(x.at, EYES, z.at);
  flight.place(spot.set(x.at, EYES, z.at));
  // A little lower than the middle: the bar is over it, and the hour goes under the sun. At the television it is all there is.
  const aside = 1 - flight.share();
  camera.setViewOffset(innerWidth, high, (innerWidth / 2 - middle.at) * aside, (-8 - high * 0.01) * aside, innerWidth, high);
  camera.updateMatrixWorld();
}

const caster = new THREE.Raycaster(), pointer = new THREE.Vector2(), stood = new THREE.Matrix4();
function ray(x = mouse.x, y = mouse.y) {
  caster.setFromCamera(pointer.set(x / innerWidth * 2 - 1, 1 - y / innerHeight * 2), camera);
  return caster.ray;
}

// Where it is on the screen.
function extent(part) {
  const { box } = parts[part].userData.body, dot = new THREE.Vector3();
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let corner = 0; corner < 8; corner++) {
    dot.set(corner & 1 ? box.max.x : box.min.x, corner & 2 ? box.max.y : box.min.y, corner & 4 ? box.max.z : box.min.z);
    dot.applyMatrix4(parts[part].matrixWorld).project(camera);
    const x = (dot.x + 1) / 2 * innerWidth, y = (1 - dot.y) / 2 * innerHeight;
    [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
  }
  return { x: left, y: top, w: right - left, h: bottom - top };
}

// The nearest part there, and how far away it is.
function meets(from) {
  let [near, first] = [Infinity, null];
  for (const [part, made] of Object.entries(parts)) {
    if (!places.isSeen(part)) continue;
    // Felt where it stands. Where it is lifted to, its edge would leave the mouse, come back, and never rest.
    const long = touches(from, places.stood(part, stood), made.userData.body);
    if (long !== null && long < near) [near, first] = [long, part];
  }
  return [first, near];
}

const spot = new THREE.Vector3();
const isBehind = (one, [x, y]) => meets(ray(x, y))[1] < one.getWorldPosition(spot).distanceTo(camera.position);

function feelAround() {
  if (mouse.held) return;
  [over, ball] = [null, null];
  if (mouse.here && rises.at > 0.9 && !flight.isFlying()) {
    ball = light.ballAt(mouse.x, mouse.y);
    if (ball && isBehind(ball, light.onScreen(ball))) ball = null;
    if (!ball) [over] = meets(ray());
  }
  for (const part of Object.keys(parts)) places.lift(part, part === over ? 0.14 : 0);
}

// As the bar has it.
const clock = (at) => {
  const all = Math.round(at * 60) % 1440;
  return `${Math.floor(all / 60)}:${`${all % 60}`.padStart(2, '0')}`;
};

// Under the sun or the moon, whichever is up, unless it is behind something.
const label = document.getElementById('hour');
function writeHour(at) {
  const [up] = light.balls(), [x, y] = light.onScreen(up), words = clock(at);
  if (label.textContent !== words) label.textContent = words;
  // Below its light, so none of that is on the words.
  label.style.transform = `translate(${x.toFixed(1)}px, ${(y + light.reach(up)).toFixed(1)}px) translateX(-50%)`;
  const shows = rises.at > 0.9 && !flight.isFlying() && (mouse.grip === 'ball' || !isBehind(up, [x, y])) ? '1' : '0';
  if (label.style.opacity !== shows) label.style.opacity = shows;
}

function tellName() {
  let now = null;
  if (ball) {
    const [x, y] = light.onScreen(ball);
    now = { part: 'sun', x, y };
  } else if (over && !mouse.held) {
    const { x, y, w, h } = extent(over);
    now = { part: over, x: x + w / 2, y: y + h };
  }
  const is = now && `${now.part} ${now.x.toFixed(0)} ${now.y.toFixed(0)}`;
  if (is === named) return;
  named = is;
  say({ says: 'over', part: null, x: 0, y: 0, ...now });
}

// ---- back to how it was looked at first ----

let touched = 0, waits = null, glide = null;

// The same view with the fewest turns to it.
const front = () => [FRONT[0] + 2 * Math.PI * Math.round((yaw.to - FRONT[0]) / (2 * Math.PI)), FRONT[1], FRONT[2]];
const looks = () => [yaw, pitch, zoom];
const isTurned = () => looks().some((value, nth) => Math.abs(value.to - front()[nth]) > 0.001);

// Nothing is drawn while it waits, and there is nothing to wait for when it is there already.
function waitAlone() {
  touched = performance.now();
  if (waits === null && !glide && isTurned()) waits = setTimeout(goBack, ALONE);
}

function goBack() {
  waits = null;
  if (told.arranging || told.covered || !isTurned()) return;
  const left = mouse.held ? ALONE : touched + ALONE - performance.now();
  if (left > 0) {
    waits = setTimeout(goBack, left);
    return;
  }
  glide = { gone: 0, from: looks().map((value) => value.at), to: front() };
  wake();
}

// It stays where it is.
const stopGlide = () => { glide = null; };

function stepGlide(dt) {
  if (!glide) return;
  glide.gone = Math.min(1, glide.gone + dt / GLIDES);
  const share = smooth(0, 1, glide.gone);
  looks().forEach((value, nth) => { value.at = value.to = mix(glide.from[nth], glide.to[nth], share); });
  if (glide.gone < 1) return;
  glide = null;
  // Without the turns it made.
  yaw.at = yaw.to = FRONT[0];
}

// ---- what Happy Mask tells it ----

function hear(words) {
  if (words.stands) hearStands(words.stands);
  if (words.views) told.views = true;
  if (words.screen) flight.show(words.screen).then(wake);
  if (words.skip) flight.skip();
  if (words.mouse) feel(words.mouse, words.x, words.y);
  if (words.wheel && !flight.isFlying()) {
    stopGlide();
    zoom.to = Math.min(1.5, Math.max(0.4, zoom.to * Math.exp(-words.wheel * 0.0016)));
    waitAlone();
  }
  if (words.falls) weather.set(words.falls, words.wind, words.much);
  if (words.arranging !== undefined && words.arranging !== told.arranging) {
    told.arranging = words.arranging;
    stopGlide();
    places.showPlaces(told.arranging);
  }
  if (words.free !== undefined) {
    const first = told.free === null;
    Object.assign(told, { free: words.free, covered: words.covered });
    [middle.to, width.to] = [(words.left + words.free) / 2, words.free - words.left];
    if (first) [middle.at, width.at] = [middle.to, width.to];
    waitAlone();
    if (told.covered) flight.end();
    if (told.covered) return rest();
  }
  if (words.flies) {
    if (mouse.held) release(false);
    stopGlide();
    flight.fly(words.flies);
  }
  wake();
}

let begins = null;
const begun = new Promise((done) => { begins = done; });

// An older window doesn't say what is behind the room, and then it is the sky.
function hearStands({ look: wears, hour, tiles, wall, behind: is = null }) {
  holds = hour;
  if (begins) {
    begins({ look: wears, tiles, wall, is });
    begins = null;
    return;
  }
  places.stand({ tiles, wall });
  light.goTo(holds ?? light.nowIs(new Date()));
  behind.set(is);
  if (wears !== look) change(wears);
}

const tellStands = () => say({ says: 'stands', look, hour: holds, ...places.placed() });

function press() {
  Object.assign(mouse, { held: true, dragged: 0, on: over, grip: null, turned: null });
  if (ball) {
    Object.assign(mouse, { grip: 'ball', held_before: holds });
    light.takeBall(ball);
  } else if (over && told.arranging) {
    mouse.grip = 'part';
    places.take(over, ray());
  }
}

function drag(dx, dy) {
  mouse.dragged += Math.hypot(dx, dy);
  if (mouse.grip === 'ball') {
    if (mouse.dragged < CLICK) return;
    light.dragBall(ray());
    holds = (light.hour.to % 24 + 24) % 24;
  } else if (mouse.grip === 'part') places.drag(ray());
  else {
    yaw.to -= dx * 0.0075;
    pitch.to = Math.min(1.25, Math.max(0.16, pitch.to + dy * 0.005));
    mouse.turned = { by: -dx * 0.0075, at: performance.now() };
  }
}

function release(lands) {
  mouse.held = false;
  const { grip, on, turned } = mouse, isClick = mouse.dragged < CLICK;
  mouse.grip = null;
  if (grip === 'ball') {
    light.takeBall(null);
    // A click on it goes back to the time it is.
    if (!lands) holds = mouse.held_before;
    else if (isClick) holds = null;
    light.goTo(holds ?? light.nowIs(new Date()));
    tellStands();
  } else if (grip === 'part') {
    if (places.drop(lands)) tellStands();
  } else if (lands && isClick) {
    if (on && !told.arranging) say({ says: 'open', part: on, ...extent(on) });
  } else if (lands && turned && performance.now() - turned.at < 60) {
    // Let go while turning, it turns on a little.
    yaw.to += Math.max(-0.9, Math.min(0.9, turned.by * 9));
  }
}

function feel(what, x, y) {
  if (what === 'away' || what === 'leave') {
    if (what === 'leave' && mouse.held) release(false);
    mouse.here = false;
    return;
  }
  const [dx, dy] = [x - mouse.x, y - mouse.y];
  Object.assign(mouse, { x, y, here: true });
  // The television is all there is, or will be.
  if (flight.isFlying()) return;
  if (what === 'press') {
    stopGlide();
    press();
  } else if (what === 'drag' && mouse.held) drag(dx, dy);
  else if (mouse.held) release(what === 'release');
  waitAlone();
}

bridge?.addEventListener('message', (event) => hear(event.data));
document.addEventListener('visibilitychange', () => { if (!document.hidden) wake(); });

// The clock on the wall always has the real time, whatever the sun says.
function showNow() {
  const now = new Date();
  turnHands(parts.clock, now);
  drawToday(parts.calendar, now);
  if (holds === null) light.goTo(light.nowIs(now));
}

function everyMinute() {
  showNow();
  wake();
  const now = new Date();
  setTimeout(everyMinute, 60_050 - (now.getSeconds() * 1000 + now.getMilliseconds()));
}

// ---- the page ----

flight.begin(() => say({ says: 'in' }));
say({ says: 'hello' });
const began = await begun;
look = began.look;
behind.begin(wake);
const [models] = await Promise.all([modelsOf(look), behind.ready(began.is)]);

Fuse.setup({ name: 'town', alpha: true, fog: false, skyLight: false, camera: { fov: 24, near: 1, far: 120 }, shadowMap: 2048, shadowArea: 9.5 });

Fuse.start({
  build() {
    // Fuse draws all the time. Until it can rest by itself, three.js' own loop is stopped and started here.
    const run = renderer.setAnimationLoop.bind(renderer);
    renderer.setAnimationLoop = (draws) => {
      const frame = (now, ...more) => {
        if (isCalm && now - before < (weather.isMoving() ? CALM : SLOW)) return;
        before = now;
        draws(now, ...more);
      };
      // Stopped from inside a frame, three.js asks for one more afterwards and never stops.
      loop = { start: () => run(frame), stop: () => queueMicrotask(() => { if (!runs) run(null); }) };
      run(frame);
    };
    // Shadows are drawn again only when something has moved, not when it is only looked at from elsewhere.
    renderer.shadowMap.autoUpdate = false;
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(70, 70), new THREE.ShadowMaterial({ color: '#0b0a18', opacity: 0.3 }));
    floor.rotation.x = -QUARTER;
    floor.position.set(places.TILE, FLOOR, places.TILE);
    floor.receiveShadow = true;
    floor.renderOrder = -1;
    scene.add(floor);
    light.hangLights();
    weather.hangWeather();
    places.build();
    behind.set(began.is, true);
    for (const part of Object.keys(models)) parts[part] = new THREE.Group();
    for (const [part, made] of Object.entries(parts)) (part in began.wall ? places.walls : scene).add(made);
    places.stand({ tiles: began.tiles, wall: began.wall }, true);
    light.goTo(holds ?? light.nowIs(new Date()));
    light.hour.at = light.hour.to;
    wear(models);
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
    const moves = things(), { sky, seconds } = weather;
    if (woke || drawn < 3 || sky.wind.at || !moves.every(is_there)) renderer.shadowMap.needsUpdate = true;
    woke = false;
    count();
    stepGlide(dt);
    for (const value of [...sights, ...moves]) step(value, dt);
    if (next && rises.at === 0) {
      wear(next);
      next = null;
      Object.assign(rises, { to: 1, speed: 4.5 });
    }
    behind.grow(dt);
    // One at a time, and only while everything stands still.
    if (told.views && isAtRest && view.wants()) view.take(places.centre, behind.GROUND, (of, files) => say({ says: 'view', of, ...files }));
    flight.step(dt);
    place();
    // How light it is follows the hour, which is where it will be drawn.
    weather.blow(dt, places.centre, light.daylight());
    drawSky(parts.weather, light.now(), sky, seconds.value);
    if (places.lookFrom(flight.isFlying() ? flight.turned(yaw.at) : yaw.at)) renderer.shadowMap.needsUpdate = true;
    places.put(rises.at, sky.wind.at, seconds.value);
    scene.updateMatrixWorld();
    const at = light.shine(places.centre);
    feelAround();
    tellName();
    writeHour(at);
    flight.draw();
    if (++drawn === 3) say({ says: 'drew' });
    if (!behind.isMoving() && came !== behind.placeNow()) say({ says: 'behind', is: (came = behind.placeNow()) });
    const still = !mouse.held && !glide && !behind.isMoving() && !flight.isMoving() && [...sights, ...things()].every(is_there);
    isCalm = still && !weather.isChanging();
    isAtRest = drawn > 3 && isCalm && !flight.isFlying();
    if (drawn > 3 && still && !weather.isMoving() && !behind.isAlive() && !(told.views && isAtRest && view.wants())) rest();
  },
});
