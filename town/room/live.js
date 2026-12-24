// The bits of the models that show something real.

import { meshOf } from './models.js';
import { smooth } from './eased.js';

const DAYS = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];

export function turnHands(clock, now) {
  const minutes = now.getMinutes(), [long, short] = ['minute-hand', 'hour-hand'].map((name) => clock.getObjectByName(name));
  if (long) long.rotation.z = -minutes / 60 * Math.PI * 2;
  if (short) short.rotation.z = -(now.getHours() % 12 + minutes / 60) / 12 * Math.PI * 2;
}

// A sheet to draw on, in place of what the model had there.
function sheetOn(mesh, wide, high, paint) {
  const sheet = Object.assign(document.createElement('canvas'), { width: wide, height: high }), drawn = new THREE.CanvasTexture(sheet);
  // Models read a picture from its top.
  Object.assign(drawn, { colorSpace: THREE.SRGBColorSpace, anisotropy: 8, flipY: false });
  mesh.material = paint(drawn);
  return { ink: sheet.getContext('2d'), wide, high, drawn, shows: null };
}

const mixed = (one, other, share) => `#${new THREE.Color(one).lerp(new THREE.Color(other), share).getHexString()}`;

// What is outside: the hour, and the same weather as over the town.
export function drawSky(window, hour, { rain, snow, wind }, seconds) {
  const pane = meshOf(window.getObjectByName('sky'));
  if (!pane) return;
  // It gives its own light: no shadow falls on the sky.
  const on = pane.userData.sheet ??= sheetOn(pane, 560, 680, (map) => new THREE.MeshBasicMaterial({ map }));
  // What falls moves on ten times a second, which is plenty behind a window.
  const over = Math.max(rain.at, snow.at), shows = [Math.round(hour * 6), Math.round(rain.at * 20), Math.round(snow.at * 20), over && Math.floor(seconds * 10)].join();
  if (on.shows === shows) return;
  on.shows = shows;
  const { ink, wide, high } = on, up = Math.sin((hour - 6) / 12 * Math.PI);
  const day = smooth(-0.18, 0.3, up), red = 1 - smooth(0.05, 0.42, Math.abs(up));
  const wet = mixed('#28304a', '#a3b2bc', day);
  const at = (dark, light, low, share = 0.8) => mixed(mixed(mixed(dark, light, day), low, red * share), wet, over * 0.62);
  const air = ink.createLinearGradient(0, 0, 0, high);
  air.addColorStop(0, at('#16204a', '#6db7dc', '#7a7fb8', 0.6));
  air.addColorStop(0.72, at('#33447a', '#d9eef0', '#ffb58a'));
  ink.fillStyle = air;
  ink.fillRect(0, 0, wide, high);
  const dot = (x, y, r, colour) => { ink.fillStyle = colour; ink.beginPath(); ink.arc(x, y, r, 0, Math.PI * 2); ink.fill(); };
  for (let k = 0; k < 70 && day < 0.6; k++) {
    ink.globalAlpha = (1 - day / 0.6) * (1 - over);
    dot(k * 173.3 % wide, k * 97.7 % 430, k % 7 ? 2 : 3.6, '#fff6dc');
  }
  ink.globalAlpha = 1 - over;
  // It comes up on the left and goes down on the right. At night the moon does.
  const [across, tall] = [((hour + (up > 0 ? 18 : 6)) % 12) / 12, Math.abs(up)];
  const [x, y] = [40 + across * (wide - 80), 520 - tall * 370];
  if (up > 0) dot(x, y, 58, mixed('#ffe08a', '#ff9d5c', red));
  else {
    dot(x, y, 44, '#fff3cf');
    for (const [dx, dy, r] of [[-14, -8, 9], [12, 12, 12], [10, -18, 6]]) dot(x + dx, y + dy, r, '#eadcb0');
  }
  ink.globalAlpha = 1;
  const cloud = at('#46578c', '#ffffff', '#ffd9c4', 0.7);
  for (const [cx, cy, size] of [[150, 235, 1], [420, 330, 0.75]]) for (const [dx, dy, r] of [[-62, 12, 34], [-20, -10, 48], [36, -2, 40], [74, 16, 28]]) dot(cx + dx * size, cy + dy * size, r * size, cloud);
  // More of them come with the rain or the snow.
  ink.globalAlpha = over;
  for (const [cx, cy, size] of [[70, 90, 1.5], [330, 60, 1.7], [520, 130, 1.4], [240, 170, 1.3]]) for (const [dx, dy, r] of [[-62, 12, 34], [-20, -10, 48], [36, -2, 40], [74, 16, 28]]) dot(cx + dx * size, cy + dy * size, r * size, mixed(cloud, wet, 0.4));
  ink.globalAlpha = 1;
  for (const [base, tall, wave, colour, dark] of [[500, 46, 0.008, '#8fc3a0', '#2c4a66'], [560, 34, 0.013, '#62a578', '#1f3a4e']]) {
    ink.fillStyle = mixed(at(dark, colour, '#c08a78', 0.35), mixed('#8e9bc0', '#f4f8fb', day), snow.at * 0.85);
    ink.beginPath();
    ink.moveTo(0, high);
    for (let x = 0; x <= wide; x += 8) ink.lineTo(x, base - Math.sin(x * wave + base) * tall);
    ink.lineTo(wide, high);
    ink.fill();
  }
  if (rain.at) {
    ink.globalAlpha = rain.at * 0.6;
    ink.strokeStyle = mixed('#8fa3cc', '#f2f8fb', day);
    ink.lineWidth = 3;
    ink.beginPath();
    for (let k = 0; k < 80; k++) {
      const x = (k * 137.5 + seconds * 260 * wind.at) % (wide + 80) - 40, y = (k * 211.3 + seconds * (900 + k % 5 * 60)) % (high + 60) - 60;
      ink.moveTo(x, y);
      ink.lineTo(x + 15 * wind.at, y + 46);
    }
    ink.stroke();
  }
  ink.globalAlpha = snow.at;
  for (let k = 0; k < 90 && snow.at; k++) {
    const x = (k * 137.5 + Math.sin(seconds * 1.4 + k) * 16 + seconds * 120 * wind.at) % (wide + 20) - 10, y = (k * 211.3 + seconds * (70 + k % 6 * 14)) % (high + 20) - 10;
    dot(x, y, 3 + k % 4 * 1.3, mixed('#aab8dc', '#ffffff', day));
  }
  ink.globalAlpha = 1;
  on.drawn.needsUpdate = true;
}

export function drawToday(calendar, now) {
  // The sheet itself is what is drawn on.
  const page = meshOf(calendar.getObjectByName('page')), today = now.toDateString();
  if (!page) return;
  const on = page.userData.sheet ??= sheetOn(page, 660, 720, (map) => new THREE.MeshStandardMaterial({ map, roughness: 0.9 }));
  if (on.shows === today) return;
  on.shows = today;
  const { ink, wide, high } = on;
  ink.fillStyle = '#fbf5e9';
  ink.fillRect(0, 0, wide, high);
  ink.textAlign = 'center';
  ink.textBaseline = 'middle';
  ink.fillStyle = '#3b2f2a';
  ink.font = '600 74px Georgia';
  ink.fillText(now.toLocaleDateString('en', { month: 'long' }), wide / 2, 74);
  const first = (new Date(now.getFullYear(), now.getMonth(), 1).getDay() + 6) % 7;
  const many = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
  const spot = (nth) => [74 + nth % 7 * 82, 262 + Math.floor(nth / 7) * 80];
  ink.font = '600 34px "Segoe UI"';
  ink.fillStyle = '#a4927f';
  DAYS.forEach((day, nth) => ink.fillText(day, spot(nth)[0], 176));
  ink.font = '600 40px "Segoe UI"';
  for (let day = 1; day <= many; day++) {
    const nth = first + day - 1, [x, y] = spot(nth), isToday = day === now.getDate();
    if (isToday) {
      ink.fillStyle = '#d9583f';
      ink.beginPath();
      ink.arc(x, y - 2, 36, 0, Math.PI * 2);
      ink.fill();
    }
    ink.fillStyle = isToday ? '#fff8ee' : nth % 7 > 4 ? '#c0684f' : '#4a3d36';
    ink.fillText(day, x, y);
  }
  on.drawn.needsUpdate = true;
}
