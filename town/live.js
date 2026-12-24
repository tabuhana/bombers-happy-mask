// The bits of the models that show something real.

const DAYS = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];

const named = (part, name) => part.getObjectByName(name);

export function turnHands(clock, now) {
  const minutes = now.getMinutes();
  named(clock, 'minute-hand').rotation.z = -minutes / 60 * Math.PI * 2;
  named(clock, 'hour-hand').rotation.z = -(now.getHours() % 12 + minutes / 60) / 12 * Math.PI * 2;
}

export function drawToday(calendar, now) {
  // The sheet itself is what is drawn on.
  const page = named(calendar, 'page').children[0], today = now.toDateString();
  if (page.userData.today === today) return;
  page.userData.today = today;
  const [wide, high] = [660, 720];
  const sheet = Object.assign(document.createElement('canvas'), { width: wide, height: high }), ink = sheet.getContext('2d');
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
  const drawn = new THREE.CanvasTexture(sheet);
  drawn.colorSpace = THREE.SRGBColorSpace;
  drawn.anisotropy = 8;
  // Models read a picture from its top.
  drawn.flipY = false;
  page.material.map?.dispose();
  page.material.map = drawn;
  page.material.needsUpdate = true;
}
