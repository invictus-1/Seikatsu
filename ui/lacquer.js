// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// The crest and the gold dust, shared by the hub and its setup.

const petal = (n) => {
  const w = Math.min(30, 262 / n);
  return `M0,-44 C${w},-56 ${w * 1.15},-82 0,-96 C${-w * 1.15},-82 ${-w},-56 0,-44Z`;
};

/** A family crest with one petal for each entry of `kinds`: 'have', 'update' or ''. */
export function crest(kinds) {
  const turn = (i) => `rotate(${(360 / kinds.length) * i})`;
  return `<svg class="crest" viewBox="-104 -104 208 208" aria-hidden="true"><defs>
<linearGradient id="leaf" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff0bd"/><stop offset=".35" stop-color="#e2b659"/><stop offset=".62" stop-color="#a87328"/><stop offset="1" stop-color="#f3d382"/></linearGradient>
<linearGradient id="shu" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff6a52"/><stop offset="1" stop-color="#a51a14"/></linearGradient></defs>
<circle r="102" fill="none" stroke="url(#leaf)" stroke-width="1.6"/><circle r="98.5" fill="none" stroke="#9a6a24" stroke-width=".5"/>
<g class="petals">${kinds.map((k, i) => `<path class="petal ${k}" data-i="${i}" transform="${turn(i)}" d="${petal(kinds.length)}"/>`).join('')}</g>
<circle r="41" fill="#8f1a14"/><circle r="41" fill="none" stroke="url(#leaf)" stroke-width="2"/><circle r="37.5" fill="none" stroke="#e2b659" stroke-width=".5"/>
<text y="13" textLength="62" lengthAdjust="spacingAndGlyphs" style="font-size:34px">生活</text></svg>`;
}

/** Gold dust drifting over the lacquer. It stops whenever the window isn't in view or in use. */
export function dust(canvas) {
  const c = canvas.getContext('2d');
  let W = 0, H = 0, grains = [], frame = 0, on = false, last = 0;
  const tones = ['#fff0bd', '#e2b659', '#b9822f'];
  const grain = (burst) => burst
    ? { x: burst.x, y: burst.y, vx: (Math.random() - .5) * 190, vy: (Math.random() - .75) * 170, r: .6 + Math.random() * 1.7, t: 0, life: .9 + Math.random() * .8, tone: tones[Math.random() * 3 | 0] }
    : { x: Math.random() * W, y: Math.random() * H, vx: 3 + Math.random() * 7, vy: -2 - Math.random() * 6, r: .4 + Math.random() * 1.2, t: Math.random() * 9, life: 0, tone: tones[Math.random() * 3 | 0] };
  const size = () => {
    const k = Math.min(devicePixelRatio, 2);
    W = innerWidth; H = innerHeight;
    canvas.width = W * k; canvas.height = H * k;
    c.setTransform(k, 0, 0, k, 0, 0);
    grains = Array.from({ length: Math.min(90, W * H / 12000 | 0) }, () => grain());
    draw(0);
  };
  const draw = (dt) => {
    c.clearRect(0, 0, W, H);
    grains = grains.filter((g) => {
      g.t += dt; g.x += g.vx * dt; g.y += g.vy * dt;
      if (g.life) { g.vy += 130 * dt; if (g.t > g.life) return false; }
      else { if (g.x > W + 4) g.x = -4; if (g.y < -4) g.y = H + 4; }
      c.globalAlpha = g.life ? 1 - g.t / g.life : .16 + .34 * (1 + Math.sin(g.t * 1.3)) / 2;
      c.fillStyle = g.tone;
      c.beginPath(); c.arc(g.x, g.y, g.r, 0, 7); c.fill();
      return true;
    });
    c.globalAlpha = 1;
  };
  const tick = (now) => {
    frame = requestAnimationFrame(tick);
    draw(Math.min(.05, (now - last) / 1000));
    last = now;
  };
  const wake = () => {
    const run = on && !document.hidden && document.hasFocus();
    if (run && !frame) { last = performance.now(); frame = requestAnimationFrame(tick); }
    if (!run && frame) { cancelAnimationFrame(frame); frame = 0; }
  };
  addEventListener('resize', size);
  for (const e of ['focus', 'blur']) addEventListener(e, wake);
  document.addEventListener('visibilitychange', wake);
  size();
  return {
    set(v) { on = v; canvas.style.display = v ? '' : 'none'; wake(); },
    /** A puff of gold from the middle of an element. */
    burst(el) {
      if (!frame || !el) return;
      const r = el.getBoundingClientRect();
      for (let i = 0; i < 46; i++) grains.push(grain({ x: r.x + r.width / 2, y: r.y + r.height / 2 }));
    },
  };
}

export const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
