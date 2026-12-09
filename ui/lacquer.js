// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// The crest, the scene and what drifts through the air, shared by the hub and its setup.
import { theme } from './themes.js';

const root = document.documentElement;
export const now = () => theme(root.dataset.theme);

/** Puts a theme on. The caller draws its crests again. */
export function wear(id, air) {
  const t = theme(id);
  root.dataset.theme = t.id;
  document.getElementById('scene').innerHTML = t.scene() + (t.sea ?? '');
  document.querySelector('.slab').innerHTML = t.scenery ?? '';
  air.change(t.air);
}

/** Opens the lid with `seal` on it. It only goes once its movement is over, however slow the first picture is. */
export function open(seal, delay) {
  const lid = document.getElementById('lid'), done = () => root.classList.remove('opening');
  document.getElementById('lid-crest').innerHTML = seal;
  root.style.setProperty('--wait', delay);
  root.classList.add('opening');
  Promise.all(lid.getAnimations({ subtree: true }).map((a) => a.finished)).then(done, done);
  return done;
}

let made = 0;
/** A name upright on its petal. */
const label = (kanji, deg, i) => `<text style="--k:${i}" class="name${kanji.length < 2 ? ' one' : ''}" x="${(71 * Math.sin(deg * Math.PI / 180)).toFixed(1)}" y="${(-71 * Math.cos(deg * Math.PI / 180) + 4.8).toFixed(1)}">${kanji}</text>`;
/** A family crest with one petal for each entry of `kinds`: 'have', 'update' or ''. `names` are the apps' kanji. */
export function crest(kinds, t = now(), names = [], shine = true) {
  const turn = (i) => `rotate(${(360 / kinds.length) * i})`, id = ++made, d = t.petal(kinds.length);
  const stops = (...l) => l.map(([at, c]) => `<stop offset="${at}" style="stop-color:var(${c})"/>`).join('');
  return `<svg class="crest" viewBox="-104 -104 208 208" aria-hidden="true" style="--leaf-fill:url(#leaf${id});--shu-fill:url(#shu${id})"><defs>
<linearGradient id="leaf${id}" x1="0" y1="0" x2="1" y2="1">${stops([0, '--m1'], [.35, '--m2'], [.62, '--m5'], [1, '--m4'])}</linearGradient>
<linearGradient id="shu${id}" x1="0" y1="0" x2="0" y2="1">${stops([0, '--up1'], [1, '--up2'])}</linearGradient>${t.defs ?? ''}</defs>${t.back ?? ''}
<circle r="102" fill="none" stroke="url(#leaf${id})" stroke-width="1.6"/><circle r="98.5" fill="none" stroke="var(--gold-lo)" stroke-width=".5"/>
<g class="petals">${kinds.map((k, i) => `<path class="petal ${k}" style="--k:${i}" data-i="${i}" transform="${turn(i)}" d="${d}"/>${t.names && names[i] ? label(names[i], 360 / kinds.length * i, i) : ''}${shine ? `<path class="glint" style="--k:${i}" transform="${turn(i)}" d="${d}"/>` : ''}`).join('')}</g>
<circle r="41" fill="var(--heart)"/><circle r="41" fill="none" stroke="url(#leaf${id})" stroke-width="2"/><circle r="37.5" fill="none" stroke="var(--heart-text)" stroke-width=".5"/>
${t.heart ?? '<text y="13" textLength="62" lengthAdjust="spacingAndGlyphs" style="font-size:34px">生活</text>'}</svg>`;
}

/** Gold dust, snow or whatever the theme has in the air. It stops whenever the window isn't in view or in use. */
export function dust(canvas) {
  const c = canvas.getContext('2d');
  let W = 0, H = 0, grains = [], frame = 0, on = false, last = 0, air = now().air;
  const from = ([a, b]) => a + Math.random() * (b - a);
  const tone = () => air.tones[Math.random() * air.tones.length | 0];
  const grain = (burst) => burst
    ? { x: burst.x, y: burst.y, vx: (Math.random() - .5) * 190, vy: (Math.random() - .75) * 170, r: .6 + Math.random() * 1.7, t: 0, life: .9 + Math.random() * .8, tone: tone() }
    : { x: Math.random() * W, y: Math.random() * H, vx: from(air.vx), vy: from(air.vy), r: from(air.r), t: Math.random() * 9, life: 0, tone: tone() };
  const size = () => {
    const k = Math.min(devicePixelRatio, 2);
    W = innerWidth; H = innerHeight;
    canvas.width = W * k; canvas.height = H * k;
    c.setTransform(k, 0, 0, k, 0, 0);
    grains = Array.from({ length: Math.min(air.n, W * H / 1080000 * air.n | 0) }, () => grain());
    draw(0);
  };
  const draw = (dt) => {
    c.clearRect(0, 0, W, H);
    grains = grains.filter((g) => {
      g.t += dt; g.x += g.vx * dt; g.y += g.vy * dt;
      if (g.life) {
        g.vy += 130 * dt;
        if (g.t > g.life) return false;
        c.globalAlpha = 1 - g.t / g.life;
        c.fillStyle = g.tone;
        c.beginPath(); c.arc(g.x, g.y, g.r, 0, 7); c.fill();
        return true;
      }
      const m = 24;
      if (g.x > W + m) g.x = -m; else if (g.x < -m) g.x = W + m;
      if (g.y > H + m) g.y = -m; else if (g.y < -m) g.y = H + m;
      const wave = (1 + Math.sin(g.t * 1.3)) / 2;
      c.globalAlpha = air.blink ? wave * wave : air.steady ?? .16 + .34 * wave;
      c.save();
      c.translate(g.x + (air.sway ? Math.sin(g.t * .9) * air.sway : 0), g.y);
      if (air.spin) c.rotate(g.t * air.spin);
      air.draw(c, g);
      c.restore();
      return true;
    });
    c.globalAlpha = 1;
  };
  const tick = (now) => {
    frame = requestAnimationFrame(tick);
    if (now - last < 7) return; // On a fast screen half the frames are plenty for something this slow.
    draw(Math.min(.05, (now - last) / 1000));
    last = now;
  };
  const wake = () => {
    const run = on && !document.hidden && document.hasFocus();
    root.classList.toggle('asleep', !run);
    if (run && !frame) { last = performance.now(); frame = requestAnimationFrame(tick); }
    if (!run && frame) { cancelAnimationFrame(frame); frame = 0; }
  };
  addEventListener('resize', size);
  for (const e of ['focus', 'blur']) addEventListener(e, wake);
  document.addEventListener('visibilitychange', wake);
  size();
  return {
    set(v) { on = v; canvas.style.display = v ? '' : 'none'; wake(); },
    change(a) { air = a; size(); },
    /** A puff of it from the middle of an element. */
    burst(el) {
      if (!frame || !el) return;
      const r = el.getBoundingClientRect();
      for (let i = 0; i < 46; i++) grains.push(grain({ x: r.x + r.width / 2, y: r.y + r.height / 2 }));
    },
  };
}

// The wave of light in motion.css
setInterval(() => {
  if (root.matches('.still, .asleep')) return;
  root.classList.add('gleam');
  setTimeout(() => root.classList.remove('gleam'), 3600);
}, 11000);

export const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
