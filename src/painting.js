"use strict";
// A living painting: one large painting, and what moves in it drawn over that, as the drawing for it does (it says all of it in its
// `paint.json`). Every place is a share of the painting, so it covers a window of any shape.
//   sky     a wider sky that slides behind what stands before it, where a mask lets it
//   lights  far ones that breathe, and some that go out and come back, each by its own clock
//   glints  where the sun catches the water, each for a moment and by its own clock
//   shine   the light on the wet road, sliding down it where a mask lets it
//   rings   where drops land
//   rain    in three depths, slanted by one wind
//   fronts  pieces in front that sway about where they hang or stand, and lift where they float
// The graphics card knows where every drop and light is, and is only told the time. So a picture costs next to nothing.
const PICTURES_A_SECOND = 30;
// It goes a little past the window, because what sways at its border would leave a gap there.
const BEYOND = 1.014;
// In seconds. After so long everything but the rings is where it was, so the time never grows too large to be exact.
const ROUND = 600;

function chances(seed) {
  let at = seed >>> 0 || 1;
  return () => { at = (at * 1664525 + 1013904223) >>> 0; return at / 4294967296; };
}

function isIn(shape, x, y) {
  let is = false;
  for (let i = 0, j = shape.length - 1; i < shape.length; j = i++) {
    const [xi, yi] = shape[i], [xj, yj] = shape[j];
    if (yi > y !== yj > y && x < (xj - xi) * (y - yi) / (yj - yi) + xi) is = !is;
  }
  return is;
}

async function picture(address) {
  const image = new Image();
  image.src = address;
  await image.decode();
  return image;
}

// So many times in a round, and a whole number of them.
const often = every => Math.max(1, Math.round(ROUND / every));

// `at` is a corner of the piece that is drawn, from 0 to 1. `put` lays a place on the painting into the window.
const PLACES = `#version 300 es
  precision highp float;
  uniform vec2 window, from, wide;
  uniform float turned;
  in vec2 at;
  vec4 lay(vec2 dots) { vec2 share = dots / window; return vec4(share.x * 2.0 - 1.0, 1.0 - share.y * 2.0, 0, 1); }
  vec2 put(vec2 place) { return from + place * wide; }
  const float TURN = 6.2831853;
`;
const COLOURS = `#version 300 es
  precision highp float;
  out vec4 colour;
`;

const PIECE = [`${PLACES}
  uniform vec4 box;
  uniform vec2 pivot;
  uniform float turn, lift;
  out vec2 on;
  void main() {
    on = at;
    vec2 middle = put(pivot), far = put(box.xy + at * box.zw) - middle;
    middle.y += lift * wide.y;
    gl_Position = lay(middle + mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * far);
  }`, `${COLOURS}
  uniform sampler2D image;
  in vec2 on;
  void main() { colour = texture(image, on); }`];

// The sky goes past both sides of the painting by a share of it, and only that much of it can be moved.
const SKY = [`${PLACES}
  uniform float high;
  out vec2 on;
  void main() { on = at; gl_Position = lay(put(vec2(at.x, at.y * high))); }`, `${COLOURS}
  uniform sampler2D image, mask;
  uniform float side, slid;
  in vec2 on;
  void main() { colour = vec4(texture(image, vec2((on.x + side - slid) / (1.0 + side * 2.0), on.y)).rgb, 1.0) * texture(mask, on).a; }`];

const SHINE = [`${PLACES}
  uniform vec4 box;
  out vec2 on;
  void main() { on = box.xy + at * (box.zw - box.xy); gl_Position = lay(put(on)); }`, `${COLOURS}
  uniform sampler2D image;
  uniform vec4 box;
  uniform float turned, bands, slides, much;
  uniform vec3 tone;
  in vec2 on;
  void main() {
    float down = (on.y - box.y) / (box.w - box.y), light = 0.0;
    for (float nth = 0.0; nth < bands; nth++) {
      float gone = fract(turned * slides + nth / bands), wavers = sin(turned * 162.0 * 6.2831853 + nth * 2.1) * 0.008;
      if (on.x < box.x + wavers || on.x > box.z + wavers) continue;
      float one = much * max(0.0, 1.0 - abs(down - gone) / (0.05 * (0.6 + gone)));
      light += one * (1.0 - light);
    }
    light *= texture(image, on).a;
    colour = vec4(tone * light, light);
  }`];

const LIGHT = [`${PLACES}
  in vec3 where;
  // How often in a round and from when, then which of them it is: it breathes, blinks or flashes.
  in vec4 tone;
  in vec3 clock;
  out vec2 on;
  out vec3 is;
  flat out float isGlint;
  void main() {
    float turns = turned * clock.x + clock.y, gone = fract(turns);
    float much = clock.z < 0.5 ? 0.775 + 0.225 * sin(turns * TURN) : clock.z < 1.5 ? step(gone, 0.5) : gone < 0.16 ? sin(gone / 0.16 * TURN / 2.0) : 0.0;
    isGlint = step(1.5, clock.z);
    is = tone.rgb * tone.a * much;
    on = at * 2.0 - 1.0;
    gl_Position = lay(put(where.xy) + on * max(1.5, where.z * wide.x));
  }`, `${COLOURS}
  in vec2 on;
  in vec3 is;
  flat in float isGlint;
  void main() { float near = max(0.0, 1.0 - length(on)); colour = vec4(is * near * mix(near, 1.0, isGlint), 0); }`];

const RING = [`${PLACES}
  in vec4 where;
  uniform float line;
  out vec2 on, reach;
  out float much;
  void main() {
    reach = vec2(where.z, where.z * 0.28) * wide.x;
    much = where.w;
    on = (at * 2.0 - 1.0) * (reach + line + 1.0);
    gl_Position = lay(put(where.xy) + on);
  }`, `${COLOURS}
  uniform vec3 tone;
  uniform float line;
  in vec2 on, reach;
  in float much;
  void main() {
    vec2 far = on / max(reach, vec2(0.01));
    float out_ = length(far), away = abs((out_ - 1.0) * out_ / max(length(far / max(reach, vec2(0.01))), 0.0001));
    float is = much * clamp(line / 2.0 + 0.5 - away, 0.0, 1.0);
    colour = vec4(tone * is, is);
  }`];

// Where it is calm only the far rain is as strong as elsewhere.
const RAIN = [`${PLACES}
  in vec4 drop;
  uniform vec4 calm;
  uniform float wind, line, tall;
  uniform vec4 tone;
  uniform bool thins;
  out vec2 on;
  flat out float reach;
  flat out vec4 is;
  void main() {
    float y = fract(drop.y + turned * drop.z) * 1.1 - 0.05;
    vec2 place = vec2(drop.x + wind * y * tall, y);
    vec2 falls = vec2(wind, 1.0) * drop.w * wide.x;
    vec2 away = max(max(calm.xy - place, place - calm.zw), 0.0);
    float quiet = thins ? floor(max(0.0, 1.0 - length(away) / 0.08) * 3.0 + 0.5) : 0.0;
    float much = tone.a * (1.0 - quiet * 0.27);
    is = vec4(tone.rgb * much, much);
    reach = length(falls);
    vec2 along = falls / reach, across = vec2(-along.y, along.x);
    float past = line / 2.0 + 1.0;
    on = vec2(mix(-past, reach + past, at.y), mix(-past, past, at.x));
    gl_Position = lay(put(place) + along * on.x + across * on.y);
  }`, `${COLOURS}
  uniform float line;
  in vec2 on;
  flat in float reach;
  flat in vec4 is;
  void main() { colour = is * clamp(line / 2.0 + 0.5 - length(vec2(on.x - clamp(on.x, 0.0, reach), on.y)), 0.0, 1.0); }`];

const parts = colour => colour.match(/[\d.]+/g).slice(0, 3).map(part => part / 255);

async function painting(folder) {
  const answer = await fetch(`${folder}/paint.json`);
  if (!answer.ok) throw new Error("it isn't there");
  const is = await answer.json(), [PW, PH] = is.size, tall = PH / PW;
  const load = name => picture(`${folder}/${name}`);
  const [base, mask, air, airMask, ...images] = await Promise.all([load(is.base), is.shine && load(is.shine.mask), is.sky && load(is.sky.src), is.sky && load(is.sky.mask), ...(is.fronts ?? []).map(front => load(front.src))]);

  const chance = chances(is.seed ?? 7), wind = is.rain?.wind ?? 0;
  const bands = (is.rain?.bands ?? []).map(band => ({
    ...band,
    drops: Array.from({ length: band.n }, () => {
      const x = chance() * (1 + Math.abs(wind)) - Math.max(wind, 0), y = chance(), fast = band.speed * (0.8 + chance() * 0.4);
      return [x, y / 1.1, often(1.1 / fast), band.len * (0.7 + chance() * 0.6)];
    }).flat(),
  }));
  const lights = (is.lights ?? []).flatMap(light => {
    const from = chance(), every = light.per ?? (light.blink ? 2.4 + chance() * 3.2 : 3 + chance() * 4), on = chance();
    return [...light.at, light.r, ...parts(light.c), light.a ?? 0.6, often(every), light.blink ? on : from, light.blink ? 1 : 0];
  });
  const rings = Array.from({ length: is.rings?.n ?? 0 }, () => ({ from: chance(), every: 0.9 + chance() * 0.7, times: -1, x: 0, y: 0 }));

  for (const at of is.glints?.at ?? []) {
    const from = chance(), every = 1.4 + chance() * 2.6, big = 0.6 + chance() * 0.8;
    lights.push(...at, is.glints.r * big, ...parts(is.glints.c), is.glints.alpha, often(every), from, 2);
  }

  const shown = document.createElement("canvas");
  const gl = shown.getContext("webgl2", { alpha: false, antialias: false, depth: false, preserveDrawingBuffer: true, powerPreference: "low-power" });
  if (!gl) throw new Error("the graphics card doesn't do that");

  const program = ([places, colours]) => {
    const made = gl.createProgram();
    for (const [kind, words] of [[gl.VERTEX_SHADER, places], [gl.FRAGMENT_SHADER, colours]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, words);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(made, shader);
    }
    gl.linkProgram(made);
    if (!gl.getProgramParameter(made, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(made));
    const uses = {};
    for (let nth = 0; nth < gl.getProgramParameter(made, gl.ACTIVE_UNIFORMS); nth++) {
      const { name } = gl.getActiveUniform(made, nth);
      uses[name] = gl.getUniformLocation(made, name);
    }
    return { made, uses };
  };
  const corners = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, corners);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
  // One of them, or many of the same kind, each with its numbers.
  const kind = (words, numbers, each = []) => {
    const it = { ...program(words), many: 1, buffer: null, array: gl.createVertexArray() };
    gl.bindVertexArray(it.array);
    const reads = (name, size, stride, from, one) => {
      const place = gl.getAttribLocation(it.made, name);
      gl.enableVertexAttribArray(place);
      gl.vertexAttribPointer(place, size, gl.FLOAT, false, stride * 4, from * 4);
      gl.vertexAttribDivisor(place, one);
    };
    gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    reads("at", 2, 0, 0, 0);
    if (numbers) {
      const stride = each.reduce((sum, [, size]) => sum + size, 0);
      it.buffer = gl.createBuffer();
      it.many = numbers.length / stride;
      gl.bindBuffer(gl.ARRAY_BUFFER, it.buffer);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(numbers), gl.DYNAMIC_DRAW);
      let from = 0;
      for (const [name, size] of each) { reads(name, size, stride, from, 1); from += size; }
    }
    return it;
  };
  const skin = image => {
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, image);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return texture;
  };

  const piece = kind(PIECE), ground = skin(base);
  const sky = air && { ...kind(SKY), skin: skin(air), mask: skin(airMask) };
  const shine = mask && { ...kind(SHINE), skin: skin(mask) };
  const glows = lights.length > 0 && kind(LIGHT, lights, [["where", 3], ["tone", 4], ["clock", 3]]);
  const lands = rings.length > 0 && kind(RING, new Array(rings.length * 4).fill(0), [["where", 4]]);
  const rains = bands.map(band => ({ band, ...kind(RAIN, band.drops, [["drop", 4]]) }));
  const fronts = (is.fronts ?? []).map((front, nth) => ({ ...front, skin: skin(images[nth]) }));
  gl.enable(gl.BLEND);

  let W = 1, H = 1, left = 0, top = 0, wide = 1, high = 1;
  const fit = () => {
    const real = devicePixelRatio || 1;
    [W, H] = [innerWidth, innerHeight].map(side => Math.max(1, Math.round(side * real)));
    [shown.width, shown.height] = [W, H];
    const by = Math.max(W / PW, H / PH) * BEYOND;
    [wide, high] = [PW * by, PH * by];
    [left, top] = [(W - wide) / 2, (H - high) / 2];
    gl.viewport(0, 0, W, H);
  };

  const uses = (it, round) => {
    gl.useProgram(it.made);
    gl.bindVertexArray(it.array);
    gl.uniform2f(it.uses.window, W, H);
    gl.uniform2f(it.uses.from, left, top);
    gl.uniform2f(it.uses.wide, wide, high);
    gl.uniform1f(it.uses.turned ?? null, round);
    return it.uses;
  };
  const puts = it => gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, it.many);
  const over = () => gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  const swings = ({ s, ph = 0 }, round) => Math.sin(round * often(s) * 2 * Math.PI + ph);
  const hang = (texture, [x, y, w, h], [px, py] = [0, 0], turn = 0, lift = 0) => {
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.uniform4f(piece.uses.box, x, y, w, h);
    gl.uniform2f(piece.uses.pivot, px, py);
    gl.uniform1f(piece.uses.turn, turn);
    gl.uniform1f(piece.uses.lift, lift);
    puts(piece);
  };

  // Each grows and fades, and then lands somewhere else.
  const land = time => {
    const { box: [x0, y0, x1, y1], shape, r, alpha } = is.rings;
    return new Float32Array(rings.flatMap((ring, nth) => {
      const since = time / ring.every + ring.from, times = Math.floor(since), gone = since - times;
      if (ring.times !== times) {
        ring.times = times;
        const chance = chances(nth * 7919 + times * 104729);
        for (let tries = 0; tries < 12; tries++) {
          [ring.x, ring.y] = [x0 + chance() * (x1 - x0), y0 + chance() * (y1 - y0)];
          if (isIn(shape, ring.x, ring.y)) break;
        }
      }
      return [ring.x, ring.y, r * (0.4 + (ring.y - y0) / (y1 - y0)) * (0.2 + gone), (1 - gone) * alpha];
    }));
  };

  const draw = time => {
    const round = time % ROUND / ROUND;
    over();
    uses(piece, round);
    hang(ground, [0, 0, 1, 1]);
    if (sky) {
      const at = uses(sky, round), { side, high, drift } = is.sky;
      gl.uniform1i(at.mask, 1);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, sky.mask);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, sky.skin);
      gl.uniform1f(at.high, high);
      gl.uniform1f(at.side, side);
      gl.uniform1f(at.slid, drift.dx * swings(drift, round));
      puts(sky);
    }
    if (shine) {
      const at = uses(shine, round);
      gl.bindTexture(gl.TEXTURE_2D, shine.skin);
      gl.uniform4f(at.box, ...is.shine.box);
      gl.uniform1f(at.bands, is.shine.bands);
      gl.uniform1f(at.slides, Math.max(1, Math.round(is.shine.speed * ROUND)));
      gl.uniform1f(at.much, is.shine.alpha);
      gl.uniform3f(at.tone, ...parts(is.shine.c ?? "255,236,210"));
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_COLOR);
      puts(shine);
    }
    if (glows) {
      uses(glows, round);
      gl.blendFunc(gl.ONE, gl.ONE);
      puts(glows);
    }
    over();
    if (lands) {
      const at = uses(lands, round);
      gl.bindBuffer(gl.ARRAY_BUFFER, lands.buffer);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, land(time));
      gl.uniform1f(at.line, Math.max(1, wide * 0.0008));
      gl.uniform3f(at.tone, ...parts(is.rings.c));
      puts(lands);
    }
    for (const rain of rains) {
      const { band } = rain, at = uses(rain, round);
      gl.uniform4f(at.calm, ...(is.calm ?? [9, 9, 9, 9]));
      gl.uniform1f(at.wind, wind);
      gl.uniform1f(at.tall, tall);
      gl.uniform1f(at.line, Math.max(1, band.w * wide / 1920));
      gl.uniform4f(at.tone, ...parts(band.c), band.a);
      gl.uniform1i(at.thins, band.name === "far" ? 0 : 1);
      puts(rain);
    }
    uses(piece, round);
    for (const { skin, at, pivot, sway, bob } of fronts) hang(skin, at, pivot, sway.deg * Math.PI / 180 * swings(sway, round), bob ? bob.dy * swings(bob, round) : 0);
  };

  let time = 0, last = 0, asked = 0, isOver = false;
  const next = now => {
    asked = 0;
    if (now - last >= 1000 / PICTURES_A_SECOND - 2) {
      // After it stood still it goes on from there.
      time += Math.min(now - last, 100) / 1000;
      last = now;
      draw(time);
    }
    if (goes && !isOver) asked = requestAnimationFrame(next);
  };
  const again = () => { fit(); draw(time); };
  addEventListener("resize", again);
  again();
  return {
    shown,
    goes() { if (goes && !asked && !isOver) { last = performance.now(); asked = requestAnimationFrame(next); } },
    stop() {
      isOver = true;
      cancelAnimationFrame(asked);
      removeEventListener("resize", again);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    },
  };
}
