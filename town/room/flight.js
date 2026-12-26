// The way to the games: the camera goes to the television until its picture is all there is to see, and the desk with its computer
// takes over from there. And the same back. The picture on the glass is the games menu's own; Happy Mask hands it over.

import { mix, smooth } from './eased.js';

const LONG = 0.62;
// A little in front of the glass, in the television's own room, and how big the glass is, for a look that doesn't say.
const GLASS = { at: [-0.08, 1.177, -0.58], size: [0.8, 0.6] };
// It comes on in the first part of the way, and in the last the picture itself comes over the page, dot for dot.
const TUNES = 0.5, COMES = [0.9, 0.995];
// So near a glass this small, less than usual is too near to be seen.
const NEAR = 0.15;

let size = GLASS.size, picture = null, seen = null, made = null;
// How far it has come, and where it goes. `asked` is the picture that was sent last.
let gone = 0, goes = 0, has = false, asked = 0, isIn = false;
let tellIn = () => {};

export const isFlying = () => gone > 0 || goes > 0;
export const isMoving = () => gone !== goes || (goes === 1 && !isIn);
export const share = () => smooth(0, 1, gone);

export function begin(says) {
  tellIn = says;
  picture = Object.assign(document.createElement('img'), { alt: '' });
  picture.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;transform-origin:0 0;pointer-events:none;opacity:0';
  document.body.append(picture);
  const sheet = new THREE.Texture(picture);
  Object.assign(sheet, { colorSpace: THREE.SRGBColorSpace, anisotropy: 8 });
  seen = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshBasicMaterial({ map: sheet, toneMapped: false, transparent: true, opacity: 0 }));
  Object.assign(seen, { visible: false, renderOrder: 5 });
}

/** In front of the glass of this television. */
export function hang(television, glass = GLASS) {
  size = glass.size;
  seen.position.fromArray(glass.at);
  seen.scale.set(...size, 1);
  television.add(seen);
}

export async function show(address) {
  const nth = ++asked;
  const next = Object.assign(new Image(), { src: address });
  await next.decode();
  if (nth !== asked) return;
  picture.src = address;
  await picture.decode();
  if (nth !== asked) return;
  // The graphics card keeps its size, so one of another size is a new one there.
  seen.material.map.dispose();
  seen.material.map.needsUpdate = true;
  has = true;
}

/** `in` and `home` take their time; `there` is the end of the way in at once. */
export function fly(where) {
  goes = where === 'home' ? 0 : 1;
  if (where === 'there') gone = 1;
  if (goes) isIn = false;
}
export const skip = () => { gone = goes; };

/** Nobody sees it any more, so it is back where it was. */
export function end() {
  [gone, goes, has, isIn] = [0, 0, false, false];
  asked++;
  draw();
}

export function step(dt) {
  gone = goes > gone ? Math.min(goes, gone + dt / LONG) : Math.max(goes, gone - dt / LONG);
  // Not before there is something to see at its end.
  if (goes === 1 && !has) gone = Math.min(gone, 0.97);
}

const [middle, away, looks, spot] = [0, 0, 0, 0].map(() => new THREE.Vector3());
const [turn, lies, view] = [new THREE.Quaternion(), new THREE.Matrix4(), new THREE.Matrix4()];
const [side, up] = [new THREE.Vector3(), new THREE.Vector3()];
const half = () => Math.tan(camera.fov * Math.PI / 360);
// How near the glass covers the whole window.
const distance = () => Math.min(size[1], size[0] / camera.aspect) / 2 / half() * 0.97;

/** Takes the camera on from where it stands and what it looks at. Round the television and not through it. */
export function place(looked) {
  const far = share();
  if (!far) {
    camera.near = 1;
    return;
  }
  seen.updateWorldMatrix(true, false);
  seen.getWorldPosition(middle);
  seen.getWorldQuaternion(turn);
  away.copy(camera.position).sub(middle).applyQuaternion(turn.clone().invert());
  const long = away.length(), way = Math.atan2(away.x, away.z), high = Math.asin(away.y / long);
  // As much nearer in each moment as in the one before.
  const now = long * (distance() / long) ** far, [w, h] = [way * (1 - smooth(0, 0.92, far)), high * (1 - smooth(0.1, 1, far))];
  camera.position.set(Math.sin(w) * Math.cos(h), Math.sin(h), Math.cos(w) * Math.cos(h)).multiplyScalar(now).applyQuaternion(turn).add(middle);
  camera.near = NEAR;
  camera.lookAt(looks.copy(looked).lerp(middle, smooth(0, 0.7, far)));
}

/** From where the room is seen, for its walls: at the glass, from in front of the television. */
export function turned(yaw) {
  const front = Math.atan2(away.set(0, 0, 1).applyQuaternion(seen.getWorldQuaternion(turn)).x, away.z);
  const off = ((front - yaw + Math.PI) % (Math.PI * 2) + Math.PI * 2) % (Math.PI * 2) - Math.PI;
  return yaw + off * share();
}

// The picture has the window's shape. From the room it fills the glass; at the glass it lies exactly where the window is.
function fit() {
  const high = 2 * distance() * half(), covers = [size[0] / (high * camera.aspect), size[1] / high], most = Math.max(...covers);
  const { repeat, offset } = seen.material.map;
  repeat.set(...covers.map((one) => mix(one / most, one, share())));
  offset.set((1 - repeat.x) / 2, (1 - repeat.y) / 2);
}

// Over the page it lies where the glass has its own, so the two are one as it comes.
function lay() {
  if (gone === 1) return void (picture.style.transform = '');
  const dot = 2 * distance() * half() / innerHeight;
  side.set(dot, 0, 0).applyQuaternion(turn);
  up.set(0, -dot, 0).applyQuaternion(turn);
  // The page's dots, counted from its top left, to where they lie in the room, to where the camera sees them, to dots again.
  lies.makeBasis(side, up, spot.crossVectors(side, up)).setPosition(spot.copy(middle).addScaledVector(side, -innerWidth / 2).addScaledVector(up, -innerHeight / 2));
  lies.premultiply(camera.matrixWorldInverse).premultiply(camera.projectionMatrix);
  lies.premultiply(view.set(innerWidth / 2, 0, 0, innerWidth / 2, 0, -innerHeight / 2, 0, innerHeight / 2, 0, 0, 1, 0, 0, 0, 0, 1));
  picture.style.transform = `matrix3d(${lies.elements.join()})`;
}

/** Once the camera stands where it will be drawn from. */
export function draw() {
  const far = share();
  seen.material.opacity = has ? smooth(0, TUNES, far) : 0;
  seen.visible = seen.material.opacity > 0;
  picture.style.opacity = has ? smooth(...COMES, far) : 0;
  if (seen.visible) fit();
  if (has && far > COMES[0]) lay();
  if (gone === 1 && goes === 1 && has && !isIn) {
    isIn = true;
    // It is on the screen only once the next one begins.
    requestAnimationFrame(() => requestAnimationFrame(() => { if (isIn) tellIn(); }));
  }
}
