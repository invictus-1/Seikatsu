// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

import { RING, SEIKATSU } from './royal/heart.js';

// The themes: a crest, a scene behind it and something in the air. Their colours are in themes.css.

const pt = (r, a) => `${(r * Math.sin(a)).toFixed(2)},${(-r * Math.cos(a)).toFixed(2)}`;
const line = (points) => `M${points.map(([r, a]) => pt(r, a)).join('L')}Z`;
/** The same scene every time. */
const dice = (seed) => () => (seed = seed * 16807 % 2147483647) / 2147483647;
const times = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join('');

// One petal of a crest with n of them, pointing up, between 44 and 96 from the middle.
const PETALS = {
  // The flower of the GitHub profile
  royal(n) {
    const R = 92, w = Math.min(30, R * .82 * Math.sin(Math.PI / n)), p = [[.5, -.5], [1.15, -.66], [1, -.84], [.9, -.98], [.4, -1.02], [0, -.965]];
    const at = (m, [x, y]) => `${(m * w * x).toFixed(2)},${(R * y).toFixed(2)}`;
    const up = p.map((q) => at(-1, q)), down = [...p.slice(0, 5).reverse().map((q) => at(1, q)), `0,${-.36 * R}`];
    return `M0,${-.36 * R}C${up.slice(0, 3).join(' ')}C${up.slice(3).join(' ')}C${down.slice(0, 3).join(' ')}C${down.slice(3).join(' ')}Z`;
  },
  lacquer(n) {
    const w = Math.min(30, 262 / n);
    return `M0,-44 C${w},-56 ${w * 1.15},-82 0,-96 C${-w * 1.15},-82 ${-w},-56 0,-44Z`;
  },
  // A cherry petal has a notch at its tip
  yozakura(n) {
    const w = Math.min(34, 300 / n);
    return `M0,-44 C${w * .5},-54 ${w * 1.25},-74 ${w * .5},-97 L0,-89 L${-w * .5},-97 C${-w * 1.25},-74 ${-w * .5},-54 0,-44Z`;
  },
  // A wave: three arcs, with the cloth showing between them
  aizome(n) {
    const w = Math.min(27, 93 * Math.sin(Math.PI / n) * .96), arc = (k) => `M${-w * k},-47 V${-94 + w * k} A${w * k},${w * k} 0 0 1 ${w * k},${-94 + w * k} V-47Z`;
    const top = (r) => `M${-r},-74 A${r},${r} 0 0 1 ${r},-74 L0,-47Z`;
    return n > 5 ? [w, w * .74, w * .5, w * .26].map((r) => top(r)).join('') : arc(1);
  },
  // A bamboo leaf, with its rib left open
  hotaru(n) {
    const w = Math.min(20, 190 / n);
    return `M0,-43 C${w * 1.1},-56 ${w},-76 ${w * .3},-98 C${-w * .5},-84 ${-w * 1.15},-62 0,-43Z M.4,-52 C${w * .25},-64 ${w * .3},-76 ${w * .24},-87 C${w * .12},-76 ${-w * .05},-64 .4,-52Z`;
  },
  // An arm of a snowflake
  yukiguni(n) {
    const w = Math.min(17, 150 / n), k = Math.min(4.4, w / 2.7);
    const barb = (y, l) => `L${k * .5},${y} L${l},${y - l * .75} L${l},${y - l * .75 - k} L${k * .5},${y - k * 1.15}`;
    const left = (y, l) => `L${-k * .5},${y - k * 1.15} L${-l},${y - l * .75 - k} L${-l},${y - l * .75} L${-k * .5},${y}`;
    return `M${k},-43 ${barb(-55, w * .62)} ${barb(-68, w)} ${barb(-82, w * .6)} L0,-98 ${left(-82, w * .6)} ${left(-68, w)} ${left(-55, w * .62)} L${-k},-43Z`;
  },
  // A segment of a lit ring, cut like a circuit
  dennou(n) {
    const a = Math.PI / n;
    return line([[47, -a * .72], [80, -a * .84], [80, -a * .3], [96, -a * .3], [96, a * .84], [47, a * .72]]) + line([[84, -a * .84], [96, -a * .84], [96, -a * .44], [84, -a * .44]]);
  },
  // A piece of a broken plate. Every edge fits the next one.
  kintsugi(n) {
    const a = Math.PI / n, g = .022, edge = [[45, 0], [57, .34], [66, -.3], [79, .3], [87, -.12], [96, .16]];
    return line([...edge.map(([r, k]) => [r, -a + g + k * a]), [97, 0], ...edge.reverse().map(([r, k]) => [r, a - g + k * a])]);
  },
  // One pull of a brush
  suiboku(n) {
    const w = Math.min(30, 290 / n);
    return `M${-w * .3},-45 C${w * .7},-50 ${w * 1.05},-70 ${w * .1},-97 C${w * .25},-84 ${-w * .1},-78 ${-w * .45},-70 C${-w * .85},-61 ${-w * .75},-48 ${-w * .3},-45Z`;
  },
};

const BLOSSOM = `<g id="blossom">${times(5, (i) => `<path transform="rotate(${i * 72})" d="M0,0C5,-3 7,-9 3,-13L0,-11L-3,-13C-7,-9 -5,-3 0,0Z"/>`)}<circle r="2" fill="#b4487c"/></g>`;

// Drawn in 420 by 760, over the left side of the window. What moves is a layer of its own (motion.css moves it),
// so the graphics card slides a finished picture instead of the page drawing it again.
const layer = (cls, body) => `<svg class="${cls}" viewBox="0 0 420 760" preserveAspectRatio="xMinYMax slice">${body}</svg>`;
const halo = (x, y, r, tone) => layer('halo', `<defs><radialGradient id="halo"><stop offset=".35" stop-color="${tone}" stop-opacity=".42"/><stop offset="1" stop-color="${tone}" stop-opacity="0"/></radialGradient></defs><circle cx="${x}" cy="${y}" r="${r}" fill="url(#halo)"/>`);
const mist = (n) => times(n, () => '<i class="haze"></i>');
const SCENES = {
  lacquer: () => '<i class="ember"></i>',
  yozakura() {
    const r = dice(11);
    const flowers = (n, x0, y0, x1, y1, s) => times(n, () => {
      const t = r(), x = x0 + (x1 - x0) * t + (r() - .5) * s, y = y0 + (y1 - y0) * t + (r() - .4) * s;
      return `<use href="#blossom" transform="translate(${x.toFixed()} ${y.toFixed()}) rotate(${(r() * 72).toFixed()}) scale(${(.55 + r() * .75).toFixed(2)})" fill="${['#f7bcd6', '#e79bc0', '#ffe0ec', '#c877a8'][r() * 4 | 0]}" opacity="${(.45 + r() * .5).toFixed(2)}"/>`;
    });
    return `${layer('', `<defs>${BLOSSOM}<radialGradient id="moon"><stop offset=".8" stop-color="#e9def8"/><stop offset="1" stop-color="#cbbce6"/></radialGradient></defs>
<circle cx="18" cy="112" r="54" fill="url(#moon)" opacity=".8"/><g fill="#b7a5d8" opacity=".35"><circle cx="14" cy="96" r="11"/><circle cx="44" cy="126" r="8"/><circle cx="40" cy="88" r="5"/></g>`)}${halo(18, 112, 128, '#b9a3ea')}${mist(1)}
${layer('bough', `<g fill="none" stroke="#110a20" stroke-linecap="round"><path stroke-width="9" d="M450,2C350,22 300,50 236,52"/><path stroke-width="5" d="M300,40C250,80 214,74 168,98M236,52C190,50 160,36 120,44"/></g>${flowers(34, 420, 14, 130, 60, 54)}${flowers(13, 300, 44, 170, 98, 34)}`)}
${layer('bough low', `<g fill="none" stroke="#110a20" stroke-linecap="round"><path stroke-width="10" d="M-20,706C40,670 40,610 22,560"/><path stroke-width="5" d="M30,650C70,640 84,668 120,664M30,610C14,570 26,540 12,500"/></g>${flowers(17, -4, 690, 20, 500, 46)}${flowers(8, 30, 650, 120, 664, 30)}`)}`;
  },
  aizome() {
    const R = 35, rows = [];
    for (let y = 0; y < 26; y++) {
      const o = Math.max(.05, Math.abs(y - 14) / 14 * .4).toFixed(2);
      rows.push(`<g opacity="${o}">${times(8, (x) => `<use href="#wave" x="${x * R * 2 + (y % 2) * R - R}" y="${y * R * .9}"/>`)}</g>`);
    }
    return `${layer('', `<defs><g id="wave"><circle r="${R}" fill="#0f2a56"/><g fill="none" stroke="#b9d4f5" stroke-width="2">${[.95, .7, .45, .2].map((k) => `<circle r="${R * k}"/>`).join('')}</g></g></defs>`)}${times(6, (i) => layer('tide', rows.slice(i * 5 - 1 < 0 ? 0 : i * 5 - 1, i * 5 + 4).join('')))}`;
  },
  hotaru() {
    const r = dice(5);
    const stalk = (x, w, lit, rib) => `<rect x="${x}" y="-10" width="${w}" height="790" fill="${lit}"/><rect x="${x + w * .18}" y="-10" width="${w * .16}" height="790" fill="${rib}" opacity=".5"/>${times(8, (i) => `<rect x="${x - 1.5}" y="${(i * 112 + (x * 37) % 90).toFixed()}" width="${w + 3}" height="${(w * .16).toFixed(1)}" rx="2" fill="${rib}"/>`)}`;
    const leaves = (n, x0, x1, y1, tone) => times(n, () => `<path transform="translate(${(x0 + r() * (x1 - x0)).toFixed()} ${(r() * y1).toFixed()}) rotate(${(20 + r() * 130).toFixed()}) scale(${(.7 + r() * .9).toFixed(2)})" d="M0,0C14,-9 38,-8 62,0C38,7 14,7 0,0Z" fill="${tone}"/>`);
    return `${layer('', `<g opacity=".55">${stalk(96, 12, '#123126', '#1d4636')}${stalk(318, 13, '#123126', '#1d4636')}${stalk(210, 9, '#0f2a20', '#183c2e')}</g>
${leaves(16, 40, 400, 70, '#14382b')}${stalk(6, 27, '#17402f', '#2c6149')}${stalk(376, 22, '#143829', '#265641')}${stalk(52, 15, '#113023', '#1f4a38')}${leaves(7, -40, 30, 640, '#1b4b38')}`)}${layer('leaves', leaves(13, -30, 130, 120, '#1f5540'))}${layer('leaves far', leaves(10, 300, 400, 90, '#1b4b38'))}`;
  },
  yukiguni() {
    const r = dice(3);
    const pine = (x, y, s) => `<g transform="translate(${x} ${y}) scale(${s})"><path d="M0,-92L15,-62H8L24,-34H13L32,0H-32L-13,-34H-24L-8,-62H-15Z" fill="#1d3150"/><path d="M0,-92L15,-62L4,-70L-3,-63L-15,-62ZM-8,-62L8,-62L24,-34L9,-45L0,-37L-11,-44L-24,-34ZM-13,-34H13L32,0L14,-13L2,-4L-12,-13L-32,0Z" fill="#dbe8f6" opacity=".82"/></g>`;
    return `${times(3, () => layer('stars', `<g fill="#fff">${times(12, () => `<circle cx="${(r() * 420).toFixed()}" cy="${(r() * 210).toFixed()}" r="${(.5 + r()).toFixed(1)}" opacity="${(.3 + r() * .6).toFixed(2)}"/>`)}</g>`))}
${layer('', `<path d="M-10,560L70,452L108,492L190,396L262,486L300,450L430,580V770H-10Z" fill="#3d5b88"/><path d="M190,396L262,486L236,476L218,496L196,462L176,484L148,444ZM70,452L108,492L84,488L66,504L40,492Z" fill="#c9daee" opacity=".13"/>`)}${mist(1)}${layer('', `
<path d="M-10,640C60,590 120,600 190,628S340,600 430,622V770H-10Z" fill="#324c74"/>`)}${mist(1)}${layer('', `<path d="M-10,704C80,660 180,700 260,690S380,672 430,684V770H-10Z" fill="#6f8ab0"/>
${pine(22, 694, .95)}${pine(62, 700, .62)}${pine(398, 690, .9)}${pine(362, 692, .55)}`)}`;
  },
  dennou() {
    const r = dice(21);
    const block = (x, w, h, tone) => `<rect x="${x}" y="${760 - h}" width="${w}" height="${h}" fill="${tone}"/>${times(h / 13 * w / 12 * .3 | 0, () => `<rect x="${(x + 4 + (r() * (w - 12) / 9 | 0) * 9).toFixed()}" y="${(768 - h + (r() * h / 12 | 0) * 12).toFixed()}" width="5" height="4" fill="${['#48e0f0', '#ff5fb0', '#ffd27a', '#6b7bd8'][r() * 4 | 0]}" opacity="${(.2 + r() * .45).toFixed(2)}"/>`)}`;
    const sign = (x, y, h, tone, marks) => `<g stroke="${tone}" fill="none"><rect x="${x}" y="${y}" width="21" height="${h}" fill="#0b0a18" stroke-width="1.6"/><rect x="${x - 3}" y="${y - 3}" width="27" height="${h + 6}" stroke-width="5" opacity=".14"/>${times(marks, (i) => `<path stroke-width="1.6" transform="translate(${x + 5} ${y + 8 + i * (h - 8) / marks})" d="${['M0,0H11M5.500,0V11M0,11H11M1,5H10', 'M0,0H11V11H0ZM0,5.500H11', 'M5.500,-1V12M0,3H11M1,11L5,5L10,11'][i % 3]}"/>`)}</g>`;
    const lights = (n) => times(n, () => `<rect x="${(r() < .5 ? 4 + (r() * 5 | 0) * 9 : 334 + (r() * 8 | 0) * 9)}" y="${436 + (r() * 24 | 0) * 12}" width="5" height="4" fill="${['#48e0f0', '#ff5fb0', '#ffd27a'][r() * 3 | 0]}" opacity=".8"/>`);
    return `${layer('', `${block(0, 58, 330, '#0c0c20')}${block(120, 64, 138, '#100d26')}${block(250, 52, 146, '#0d0c21')}${block(330, 90, 360, '#0c0c20')}${block(54, 76, 112, '#0a0a18')}`)}<i class="train"></i>${layer('', `${block(170, 92, 100, '#0a0a18')}${block(292, 60, 120, '#0a0a18')}<path d="M19,0V89" stroke="#1b2238" stroke-width="2"/>`)}${times(2, () => layer('stars', lights(9)))}
${layer('neon', sign(8, 452, 118, '#ff4fa8', 5))}${layer('neon', sign(384, 424, 96, '#43e3f0', 4))}${layer('neon', sign(9, 92, 74, '#43e3f0', 3))}`;
  },
  kintsugi() {
    const crack = (d, w) => `<path d="${d}" stroke="#b78324" stroke-width="${w + 1.2}"/><path d="${d}" stroke="#e8bf5c" stroke-width="${w * .55}"/>`;
    const drawn = `<g fill="none" stroke-linejoin="round" stroke-linecap="round">${crack('M-5,118L34,134L52,96L96,84L112,44L156,30L168,-5', 3.4)}${crack('M96,84L128,98L150,90M52,96L34,70L-5,62', 2)}${crack('M34,134L26,176L40,214L14,262L22,320L-5,352', 2.6)}${crack('M425,560L396,584L404,622L372,652L378,690L350,712L354,765', 3)}${crack('M404,622L425,634M372,652L340,648L322,664', 1.8)}${crack('M-5,612L18,628L14,664L40,690L34,765', 2.2)}</g>`;
    const mask = encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 760" preserveAspectRatio="xMinYMax slice">${drawn}</svg>`).replace(/'/g, '%27');
    return `${layer('', drawn)}<i class="vein" style="--veins:url('data:image/svg+xml,${mask}')"></i>`;
  },
  suiboku: () => `${layer('', `<defs>${[['a', '#8d8a82', .34], ['b', '#5c5a54', .42], ['c', '#2c2b29', .5]].map(([id, c, o]) => `<linearGradient id="wash-${id}" x2="0" y2="1"><stop offset="0" stop-color="${c}" stop-opacity="${o}"/><stop offset=".75" stop-color="${c}" stop-opacity="0"/></linearGradient>`).join('')}</defs>
<circle cx="306" cy="84" r="27" fill="#c23524" opacity=".88"/>`)}${halo(306, 84, 62, '#c23524')}${layer('birds', `
<g fill="none" stroke="#2c2b29" stroke-linecap="round" stroke-width="2.2"><path d="M34,92q9,-9 15,0q8,-8 16,-1M76,70q7,-7 12,0q6,-6 12,-1M16,124q6,-6 10,0q5,-5 10,-1"/></g>`)}${layer('', `
<path d="M-10,600C30,566 44,500 84,470C104,456 112,500 140,512C176,520 190,444 226,418C250,404 262,470 296,496C330,516 360,486 430,540V770H-10Z" fill="url(#wash-a)"/>`)}${mist(1)}${layer('', `
<path d="M-10,600C20,590 36,560 62,566C100,580 120,640 190,640C260,640 330,566 372,548C396,540 410,570 430,576V770H-10Z" fill="url(#wash-b)"/>`)}${mist(1)}${layer('', `
<path d="M-10,648C14,628 30,640 52,668C84,706 130,716 210,716C300,716 350,690 380,650C396,630 412,634 430,640V770H-10Z" fill="url(#wash-c)"/>`)}${layer('pine', `
<g stroke="#1f1e1c" fill="none" stroke-linecap="round" opacity=".8"><path stroke-width="4" d="M20,650C28,622 14,604 30,574"/><path stroke-width="2.2" d="M24,618C36,610 46,612 56,604M26,596C16,590 10,590 0,584"/></g>
<g fill="#262523" opacity=".72"><ellipse cx="32" cy="568" rx="25" ry="7"/><ellipse cx="58" cy="600" rx="19" ry="5.500"/><ellipse cx="4" cy="580" rx="17" ry="5"/><ellipse cx="40" cy="556" rx="14" ry="5"/></g>`)}`,
};

// What drifts in the air: how many, how fast (in pixels a second) and how one is drawn at 0,0.
const glow = (c, g, s) => { c.fillStyle = g.tone; const a = c.globalAlpha; c.globalAlpha = a * .13; c.beginPath(); c.arc(0, 0, g.r * s, 0, 7); c.fill(); c.globalAlpha = a * .25; c.beginPath(); c.arc(0, 0, g.r * s * .5, 0, 7); c.fill(); c.globalAlpha = a; c.beginPath(); c.arc(0, 0, g.r, 0, 7); c.fill(); };
const dot = (c, g) => { c.fillStyle = g.tone; c.beginPath(); c.arc(0, 0, g.r, 0, 7); c.fill(); };
const petalShape = (c, g) => { c.fillStyle = g.tone; c.scale(.45 + .5 * Math.abs(Math.sin(g.t * 1.1)), 1); c.beginPath(); c.moveTo(0, -g.r); c.bezierCurveTo(g.r * .9, -g.r * .5, g.r * .8, g.r * .6, 0, g.r); c.bezierCurveTo(-g.r * .8, g.r * .6, -g.r * .9, -g.r * .5, 0, -g.r); c.fill(); };
const AIR = {
  royal: { n: 30, vx: [4, 16], vy: [14, 32], r: [3, 5.5], steady: .8, sway: 12, spin: .8, tones: ['#9a4be0', '#b983ee', '#d9a63a', '#dcc8f3'], draw: petalShape },
  lacquer: { n: 90, vx: [3, 10], vy: [-8, -2], r: [.4, 1.6], tones: ['#fff0bd', '#e2b659', '#b9822f'], draw: dot },
  yozakura: { n: 34, vx: [8, 26], vy: [14, 34], r: [2.4, 5], steady: .75, sway: 12, spin: 1, tones: ['#ffd9e8', '#f5b5cf', '#e08fb8'], draw(c, g) { c.fillStyle = g.tone; c.scale(1, .45 + .5 * Math.abs(Math.sin(g.t * 1.1))); c.beginPath(); c.moveTo(0, g.r); c.quadraticCurveTo(g.r * 1.3, 0, g.r * .4, -g.r); c.lineTo(0, -g.r * .6); c.lineTo(-g.r * .4, -g.r); c.quadraticCurveTo(-g.r * 1.3, 0, 0, g.r); c.fill(); } },
  aizome: { n: 34, vx: [-2, 4], vy: [-16, -5], r: [1.5, 5], steady: .35, sway: 5, tones: ['#fff', '#cfe3ff', '#8fb8e8'], draw(c, g) { c.strokeStyle = g.tone; c.lineWidth = 1; c.beginPath(); c.arc(0, 0, g.r, 0, 7); c.stroke(); } },
  hotaru: { n: 26, vx: [-9, 9], vy: [-7, 4], r: [1.1, 2.1], blink: 1, sway: 16, tones: ['#eaff8a', '#d3f25c', '#f7ffc4'], draw: (c, g) => glow(c, g, 7) },
  yukiguni: { n: 90, vx: [-12, 2], vy: [16, 46], r: [.8, 2.6], steady: .8, sway: 8, tones: ['#fff', '#eaf3fc', '#d3e4f6'], draw: dot },
  dennou: { n: 60, vx: [-40, -34], vy: [420, 640], r: [9, 22], steady: .28, tones: ['#6fe9f7', '#9fb6ff', '#ff8fca'], draw(c, g) { c.strokeStyle = g.tone; c.lineWidth = 1; c.beginPath(); c.moveTo(0, 0); c.lineTo(g.r * .07, -g.r); c.stroke(); } },
  kintsugi: { n: 26, vx: [-4, 5], vy: [5, 14], r: [1.4, 3.4], steady: .85, sway: 6, spin: .7, tones: ['#d9a73a', '#b98a2f', '#edc96a'], draw(c, g) { c.fillStyle = g.tone; c.scale(1, .25 + .75 * Math.abs(Math.sin(g.t * 1.2))); c.fillRect(-g.r, -g.r, g.r * 2, g.r * 1.7); } },
  suiboku: { n: 12, vx: [2, 7], vy: [-3, 3], r: [1.2, 3.4], steady: .2, sway: 5, tones: ['#1b1a19', '#5a564e', '#1b1a19'], draw: (c, g) => glow(c, g, 5) },
};

/** In the order Preferences shows them. */
export const THEMES = [
  ['royal', 'Royal Wisteria', '藤紫'], ['lacquer', 'Lacquer', '蒔絵'], ['yozakura', 'Night Blossom', '夜桜'], ['aizome', 'Indigo', '藍染'], ['hotaru', 'Fireflies', '蛍火'],
  ['yukiguni', 'Snow Country', '雪国'], ['dennou', 'Neon Rain', '電脳'], ['kintsugi', 'Kintsugi', '金継'], ['suiboku', 'Ink and Paper', '水墨'],
].map(([id, name, kanji]) => ({ id, name, kanji, petal: PETALS[id], scene: SCENES[id] ?? (() => ''), air: AIR[id] }));

// Only the royal crest has a window behind it, names on its petals and a heart written with a brush.
// Its marble has light in its veins, mist, a crane and wisteria, and there is a sea along the bottom.
Object.assign(THEMES[0], {
  scenery: `<i class="scenery"><i class="vein"></i><i class="mist"></i><i class="mist"></i><i class="crane"></i><i class="vines">${times(4, () => '<i></i>')}</i></i>`,
  sea: `<i class="sea">${times(3, () => '<i></i>')}</i>`,
  hang: true, names: true,
  heart: `<path d="${RING}" transform="scale(.8)" fill="var(--leaf-fill)"/><path d="${SEIKATSU}" fill="#1c0638" stroke="#1c0638" stroke-linejoin="round"/>`,
  back: `<circle r="102" fill="url(#night)"/><g clip-path="url(#round)"><path d="${times(8, (i) => `M${i * 24 - 84},-98V98M-98,${i * 24 - 84}H98`)}" stroke="#e2b551" stroke-opacity=".35" fill="none"/></g>`,
  defs: '<radialGradient id="night"><stop offset=".4" stop-color="#7a2fd0"/><stop offset="1" stop-color="#1c0638"/></radialGradient><clipPath id="round"><circle r="98"/></clipPath>',
});

/** What the apps' names mean, as on the GitHub profile. */
export const MEANS = {
  hizou: 'a hidden treasure', tasogare: 'twilight', doga: 'moving pictures', ongaku: 'music', kanade: 'to play music', gazou: 'image', shorui: 'documents',
  shoko: 'the archive', katsudo: 'activity', saihai: 'taking command', zakki: 'jottings', kura: 'the storehouse', tenki: 'weather', shimatsu: 'beginning and end', honryuu: 'a rushing stream', akari: 'a light in the night', sekisho: 'the gate on the road',
  hikyaku: 'flying feet', kaido: 'the highway', noren: 'the cloth over the door',
};

export const theme = (id) => THEMES.find((t) => t.id === id) ?? THEMES[0];
