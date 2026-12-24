// Where things stand: tiles on places on the floor, the rest on two walls that aren't there. The walls stay where they are. One that
// comes between you and the room fades with all that is on it, and is back once it is behind again.

import { eased, mix, smooth } from './eased.js';

const QUARTER = Math.PI / 2;
export const TILE = 3.2, HIGH = 2.15;
const ACROSS = 3, HOOKS = 3, APART = 2.45;
const HELD = 0.55;
// What is lifted off a wall comes out more than it goes up.
const OUT = 0.9, UP = 0.25;

export const parts = {};
export const centre = { x: eased(TILE, 6), z: eased(TILE, 6) };
export const walls = new THREE.Group();
export const shows = eased(0, 10);
const far = { left: eased(TILE * 1.8, 6), right: eased(TILE * 1.8, 6) };
const spots = {};
const free = [];
let stands = null;

const values = () => [centre.x, centre.z, shows, far.left, far.right, ...Object.values(spots).flatMap((spot) => Object.values(spot.goes))];
export const moving = () => values();
export const isOnWall = (part) => part in stands.wall;
export const placed = () => stands;

// How much of either wall there is to see.
const seen = { left: 1, right: 1 };
// Says whether that has changed, since their shadows go with them.
export function lookFrom(yaw) {
  const { left, right } = seen;
  seen.left = smooth(-0.24, 0.1, Math.sin(yaw));
  seen.right = smooth(-0.24, 0.1, Math.cos(yaw));
  return seen.left !== left || seen.right !== right;
}
// What is mostly gone can't be pressed, nor can anything be hung there.
const is_there = (side) => seen[side] > 0.5;
export const isSeen = (part) => !isOnWall(part) || is_there(stands.wall[part][0]);

const hook = (nth) => (nth - (HOOKS - 1) / 2) * APART;
const goal = (part) => {
  if (!isOnWall(part)) return { x: stands.tiles[part][0] * TILE, z: stands.tiles[part][1] * TILE };
  const [side, nth] = stands.wall[part];
  return { side: side === 'left' ? 0 : 1, along: hook(nth) };
};

// `now` puts them there at once.
export function stand(new_stands, now = false) {
  stands = new_stands;
  for (const part of [...Object.keys(stands.tiles), ...Object.keys(stands.wall)]) {
    const spot = spots[part] ??= { goes: Object.fromEntries(Object.entries(goal(part)).map(([name, at]) => [name, eased(at, 11)])) };
    spot.goes.lift ??= eased(0, 14);
    spot.stood ??= new THREE.Vector3();
    aim(part, goal(part), now);
  }
  settle(now);
}

function aim(part, to, now = false) {
  for (const [name, at] of Object.entries(to)) {
    spots[part].goes[name].to = at;
    if (now) spots[part].goes[name].at = at;
  }
}

export const lift = (part, high) => { spots[part].goes.lift.to = high; };

// Where it is in the room when it isn't lifted.
export function stood(part, to) {
  const { quaternion, scale, parent } = parts[part];
  return to.compose(spots[part].stood, quaternion, scale).premultiply(parent.matrixWorld);
}

// The middle of what is there, and the walls as near as that lets them. While things are moved, of all the places.
function settle(now = false) {
  const cells = Object.values(stands.tiles), both = (of) => { const all = cells.map(of); return (Math.min(...all) + Math.max(...all)) / 2; };
  // Between the middle of all of them and the middle of how far they reach, seen from a corner.
  const [deep, wide] = [both(([x, z]) => x + z), both(([x, z]) => x - z)], reach = [(deep + wide) / 2, (deep - wide) / 2];
  const middle = (nth) => (cells.reduce((sum, cell) => sum + cell[nth], 0) / cells.length + reach[nth]) / 2;
  const all = shows.to > 0, half = (ACROSS - 1) / 2;
  centre.x.to = (all ? half : middle(0)) * TILE;
  centre.z.to = (all ? half : middle(1)) * TILE;
  for (const [side, nth, value] of [['left', 0, centre.x], ['right', 1, centre.z]]) {
    const long = all ? half : Math.max(...cells.map((cell) => value.to / TILE - cell[nth]));
    far[side].to = long * TILE + 2.15;
  }
  if (now) for (const value of [centre.x, centre.z, far.left, far.right]) value.at = value.to;
}

export function showPlaces(on) {
  shows.to = on ? 1 : 0;
  if (stands) settle();
}

// ---- the free places ----

function outline(wide, high, round, line) {
  const around = (w, h, r, shape) => {
    shape.moveTo(-w + r, -h);
    for (const [x, y, from] of [[w - r, -h + r, 3], [w - r, h - r, 0], [-w + r, h - r, 1], [-w + r, -h + r, 2]]) shape.absarc(x, y, r, from * QUARTER, (from + 1) * QUARTER, false);
    return shape;
  };
  const shape = around(wide / 2, high / 2, round, new THREE.Shape());
  shape.holes.push(around(wide / 2 - line, high / 2 - line, round - line, new THREE.Path()));
  return new THREE.ShapeGeometry(shape, 8);
}

export function build() {
  const add = (kind, place, shape, to, set) => {
    const mesh = new THREE.Mesh(shape, new THREE.MeshBasicMaterial({ color: '#ffffff', transparent: true, opacity: 0, depthWrite: false, side: THREE.DoubleSide }));
    mesh.renderOrder = 2;
    set(mesh);
    to.add(mesh);
    free.push({ kind, place, mesh });
  };
  const [tile, sheet] = [outline(2.9, 2.9, 0.34, 0.055), outline(1.9, 2.4, 0.26, 0.05)];
  for (let x = 0; x < ACROSS; x++) for (let z = 0; z < ACROSS; z++) {
    add('tiles', [x, z], tile, scene, (mesh) => { mesh.rotation.x = -QUARTER; mesh.position.set(x * TILE, 0, z * TILE); });
  }
  for (const side of ['left', 'right']) for (let nth = 0; nth < HOOKS; nth++) {
    add('wall', [side, nth], sheet, walls, (mesh) => { mesh.userData.side = side; mesh.userData.along = hook(nth); mesh.rotation.y = side === 'left' ? QUARTER : 0; });
  }
  scene.add(walls);
}

const same = (one, two) => one[0] === two[0] && one[1] === two[1];
const whoIsAt = (kind, place) => Object.keys(stands[kind]).find((part) => same(stands[kind][part], place)) ?? null;

// ---- moving one ----

let held = null;
const dot = new THREE.Vector3(), ray = new THREE.Ray(), back = new THREE.Matrix4(), plane = new THREE.Plane();

function under(from) {
  if (!isOnWall(held.part)) {
    const on = from.intersectPlane(plane.setComponents(0, 1, 0, -HELD), dot);
    return on && { x: on.x, z: on.z };
  }
  ray.copy(from).applyMatrix4(back.copy(walls.matrixWorld).invert());
  const meets = [['left', plane.setComponents(1, 0, 0, far.left.at)], ['right', new THREE.Plane(new THREE.Vector3(0, 0, 1), far.right.at)]].flatMap(([side, wall]) => {
    const long = is_there(side) ? ray.distanceToPlane(wall) : null;
    if (long === null) return [];
    const at = ray.at(long, new THREE.Vector3());
    return [{ long, side: side === 'left' ? 0 : 1, along: side === 'left' ? -at.z : at.x }];
  });
  // The one that is in front of the other.
  const near = meets.sort((a, b) => a.long - b.long)[0];
  // Counted from the corner outwards on either.
  return near && { side: near.side, along: near.side ? near.along : -near.along };
}

export function take(part, from) {
  held = { part, was: structuredClone(stands), off: null };
  const at = under(from);
  held.off = at && !isOnWall(part) ? { x: spots[part].goes.x.at - at.x, z: spots[part].goes.z.at - at.z } : null;
  lift(part, HELD);
}

export function drag(from) {
  const at = under(from), { part, was, off } = held, kind = isOnWall(part) ? 'wall' : 'tiles';
  if (!at) return;
  let near;
  if (kind === 'tiles') {
    const cell = (value) => Math.min(ACROSS - 1, Math.max(0, Math.round(value / TILE)));
    const [x, z] = [at.x + (off?.x ?? 0), at.z + (off?.z ?? 0)], most = (ACROSS - 0.4) * TILE, keep = (value) => Math.min(most, Math.max(-0.6 * TILE, value));
    near = [cell(x), cell(z)];
    held.at = { x: keep(x), z: keep(z) };
  } else {
    const most = hook(HOOKS - 1) + 0.6, along = Math.min(most, Math.max(-most, at.along));
    near = [at.side ? 'right' : 'left', Math.min(HOOKS - 1, Math.max(0, Math.round(along / APART + (HOOKS - 1) / 2)))];
    held.at = { side: at.side, along };
  }
  // Who stands there goes to where this one came from.
  const next = structuredClone(was), there = Object.keys(was[kind]).find((one) => one !== part && same(was[kind][one], near));
  if (there) next[kind][there] = was[kind][part];
  next[kind][part] = near;
  stand(next);
  aim(part, held.at);
}

// Whether anything has moved.
export function drop(stays) {
  const { part, was } = held;
  held = null;
  stand(stays ? stands : was);
  lift(part, 0);
  return JSON.stringify(stands) !== JSON.stringify(was);
}

// ---- before each picture ----

// So that a thing on its way out isn't seen through itself, how deep it is comes first, and its colours after.
const DEEP = new THREE.MeshBasicMaterial({ colorWrite: false, transparent: true });

// Its shadow goes along with it: fewer and fewer specks of it are cast, which the soft border of a shadow runs together.
function shadeOf(made) {
  const left = { value: 1 }, shade = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  shade.onBeforeCompile = (program) => {
    program.uniforms.left = left;
    program.fragmentShader = program.fragmentShader
      .replace('void main() {', 'uniform float left;\nvoid main() {\n  if (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) >= left) discard;');
  };
  made.userData.left = left;
  return shade;
}

function fade(made, shows) {
  if (made.userData.shows === shows) return;
  made.userData.shows = shows;
  const shade = made.userData.left ? null : shadeOf(made);
  made.userData.left.value = shows;
  const all = [];
  made.traverse((mesh) => { if (mesh.isMesh && mesh.material !== DEEP) all.push(mesh); });
  for (const mesh of all) {
    const { material } = mesh, is = material.userData;
    if (shade) mesh.customDepthMaterial = shade;
    if (is.whole === undefined) {
      [is.whole, is.isGlass] = [material.opacity, material.transparent];
      // From here on it is drawn after what can't be seen through, so nothing has to be made anew when it fades.
      if (!is.isGlass) Object.assign(material, { transparent: true, needsUpdate: true });
    }
    if (!is.isGlass && !mesh.userData.deep) {
      mesh.renderOrder = 1;
      mesh.userData.deep = new THREE.Mesh(mesh.geometry, DEEP);
      mesh.add(mesh.userData.deep);
    }
    if (mesh.userData.deep) mesh.userData.deep.visible = shows > 0 && shows < 1;
    Object.assign(material, { opacity: is.whole * shows, colorWrite: shows > 0, depthWrite: shows > 0 && !is.isGlass });
  }
}

// `wind` is how much of it there is, `seconds` how far along it is.
export function put(rises, wind, seconds) {
  walls.position.set(centre.x.at, 0, centre.z.at);
  for (const { kind, place, mesh } of free) {
    const who = whoIsAt(kind, place), aimed = held && who === held.part;
    mesh.material.opacity = shows.at * (aimed ? 0.95 : who ? 0 : 0.42) * (kind === 'wall' ? seen[place[0]] : 1);
    mesh.visible = mesh.material.opacity > 0.004;
    if (kind === 'wall') {
      const { side, along } = mesh.userData;
      mesh.position.set(side === 'left' ? -far.left.at : along, HIGH, side === 'left' ? along : -far.right.at);
    }
  }
  Object.entries(spots).forEach(([part, { goes, stood }], nth) => {
    const come = Math.min(1, Math.max(0, rises * 1.6 - nth * 0.06)), low = (1 - come) ** 2, made = parts[part];
    // Tiles float, so the wind rocks them. What hangs swings.
    const [rocks, tips] = [Math.sin(seconds * 1.25 + nth * 2.1) * wind, Math.sin(seconds * 0.95 + nth * 1.3) * wind];
    if (isOnWall(part)) {
      const side = goes.side.at, out = goes.lift.at * OUT;
      stood.set(mix(-far.left.at, goes.along.at, side), HIGH, mix(goes.along.at, -far.right.at, side));
      made.position.set(out * (1 - side), goes.lift.at * UP, out * side);
      made.rotation.set(0, mix(QUARTER, 0, side), rocks * 0.022);
      for (const one of made.children) fade(one, mix(seen.left, seen.right, side));
    } else {
      stood.set(goes.x.at, 0, goes.z.at);
      made.position.set(0, goes.lift.at + rocks * 0.045, 0);
      made.rotation.set(tips * 0.012, 0, rocks * 0.012);
    }
    stood.y -= low * 1.6;
    made.position.add(stood);
    made.scale.setScalar(Math.max(0.001, 1 - low));
  });
}
