// Pictures of the place behind the room as somebody sees it who looks out of a window there: by day, with a low sun and at night. The
// games desk has them in its window. They are drawn in front of a true picture, so nobody sees them being made.

import * as behind from './behind.js';
import * as light from './light.js';
import { sky } from './weather.js';

// The shape of the desk's window.
const [WIDE, HIGH] = [1160, 840];
const HOURS = { day: 11, low: 17.6, night: 22 };
// Where the eyes are over the ground, and how wide they see.
const EYES = 2.6, OPENING = 40;
// Which way they look, in degrees, and how far up: at the trunks, at the house across the street, at the cottage and its landing.
const WAYS = { forest: [82, -0.1], city: [170, 0.09], river: [190, 0.02] };

const sheet = Object.assign(document.createElement('canvas'), { width: WIDE, height: HIGH }), ink = sheet.getContext('2d');
const [port, looks] = [new THREE.Vector4(), new THREE.Vector3()];
let of = null, left = [], taken = null, kept = {};

/** Whether there is one more to take of what is there now. */
export function wants() {
  const now = behind.placeNow();
  if (!now || now === taken) return false;
  if (now !== of) [of, left, kept] = [now, Object.keys(HOURS), {}];
  return left.length > 0;
}

// The page's own sky, as `light.js` has it: 50% 46%, and out to the farthest corner.
function paintSky(colours) {
  ink.save();
  ink.translate(WIDE * 0.5, HIGH * 0.46);
  ink.scale(WIDE * 0.7071, HIGH * 0.7637);
  const air = ink.createRadialGradient(0, 0, 0, 0, 0, 1);
  [0, 0.52, 1].forEach((at, nth) => air.addColorStop(at, colours[nth]));
  ink.fillStyle = air;
  ink.fillRect(-1, -1, 2, 2);
  ink.restore();
}

/** Takes the next one. Whatever it changes is set again for the true picture after it. */
export function take(centre, ground, done) {
  const hour = left.shift(), [turn, up] = WAYS[of], [x, z] = [Math.sin(turn * Math.PI / 180), Math.cos(turn * Math.PI / 180)], all = scene.children.map((one) => [one, one.visible]), was = [light.hour.at, sky.rain.at, sky.snow.at];
  const { fov, aspect, near } = camera, shadows = renderer.shadowMap.needsUpdate, dots = renderer.getPixelRatio();
  const each = Math.min(innerWidth / WIDE, innerHeight / HIGH), [w, h] = [Math.floor(WIDE * each), Math.floor(HIGH * each)];
  renderer.getViewport(port);
  // The desk's window has weather of its own.
  [light.hour.at, sky.rain.at, sky.snow.at] = [HOURS[hour], 0, 0];
  camera.clearViewOffset();
  Object.assign(camera, { fov: OPENING, aspect: WIDE / HIGH, near: 0.3 });
  camera.updateProjectionMatrix();
  camera.position.set(centre.x.at - x, ground + EYES, centre.z.at - z);
  camera.lookAt(looks.set(x, up, z).add(camera.position));
  camera.updateMatrixWorld();
  light.shine(centre);
  behind.drawnOn(w * dots, h * dots);
  for (const [one] of all) one.visible = one.isLight || one === behind.group() || (one === light.stars && one.visible);
  renderer.shadowMap.needsUpdate = false;
  renderer.setViewport(0, 0, w, h);
  renderer.render(scene, camera);
  paintSky(light.painted);
  ink.drawImage(renderer.domElement, 0, renderer.domElement.height - h * dots, w * dots, h * dots, 0, 0, WIDE, HIGH);
  renderer.setViewport(port);
  renderer.shadowMap.needsUpdate = shadows;
  for (const [one, visible] of all) one.visible = visible;
  Object.assign(camera, { fov, aspect, near });
  [light.hour.at, sky.rain.at, sky.snow.at] = was;

  const name = of, pictures = kept, isLast = !left.length;
  if (isLast) taken = name;
  pictures[hour] = new Promise((has) => sheet.toBlob((file) => {
    const reads = new FileReader();
    reads.onload = () => has(reads.result);
    reads.readAsDataURL(file);
  }, 'image/jpeg', 0.88));
  if (!isLast) return;
  const hours = Object.keys(HOURS);
  Promise.all(hours.map((one) => pictures[one])).then((files) => done(name, Object.fromEntries(hours.map((one, nth) => [one, files[nth]]))));
}
