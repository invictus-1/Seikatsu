// Looks at every page in every language, with the made-up state of dev/mock.js, in a browser without a window.
// node dev/look.mjs [--shots <folder>] [--langs de,ru,long] [--themes royal,lacquer] [--sizes 980x640] [--pages apps,detail]
// It says what is cut off, on two lines although it is a button, or outside the window. --shots also keeps the pictures.
// For the README: --wait 4500 until everything hangs still, --scale 1.5, and --as 1.6.0 for the version shown.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, writeFileSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, extname } from 'node:path';

const root = new URL('..', import.meta.url), args = process.argv.slice(2);
const option = (name, or) => { const i = args.indexOf(`--${name}`); return i < 0 ? or : args[i + 1]; };
const some = (name, or) => option(name, or).split(',');
const langs = some('langs', 'en,de,es,ru,zh,ja,ko,long'), themes = some('themes', 'royal,lacquer'), sizes = some('sizes', '1240x800,980x640'), shots = option('shots', '');
const PAGES = {
  apps: ['ui/index.html', ''],
  all: ['ui/index.html?all', ''],
  fresh: ['ui/index.html?fresh', "document.getElementById('main-act').click()"],
  extras: ['ui/index.html', "document.querySelector('[data-tray=extras]').click()"],
  desktop: ['ui/index.html?current', "document.querySelector('[data-tray=desktop]').click()"],
  desk: ['ui/index.html?all', "document.querySelector('[data-tray=desktop]').click(); document.querySelector('[data-id=kaido]').click()"],
  detail: ['ui/index.html', "document.querySelector('[data-id=ongaku]').click()"],
  hand: ['ui/index.html?fresh', "document.querySelector('[data-id=saihai]').click()"],
  lost: ['ui/index.html?all&lost=tenki,ongaku,kanade,gazou,doga,shorui,katsudo,saihai', ''],
  lostpage: ['ui/index.html?all&lost=tenki,saihai', "document.querySelector('[data-id=saihai]').click()"],
  notes: ['ui/index.html', "{ const s = document.getElementById('seek'); s.value = 'tea'; s.dispatchEvent(new Event('input')); }"],
  list: ['ui/index.html?fresh', "document.getElementById('main-act').click(); setTimeout(() => document.getElementById('main-act').click(), 200)"],
  prefs: ['ui/index.html', "document.getElementById('prefs-open').click()"],
  settings: ['ui/index.html?unreadable', "document.getElementById('prefs-open').click()"],
  reset: ['ui/index.html?unreadable&blocked', "document.getElementById('prefs-open').click(); document.getElementById('reset-ask').click(); document.getElementById('reset-yes').click()"],
  problems: ['ui/index.html?problems&crashed', "document.getElementById('prefs-open').click(); document.getElementById('problems-open').click()"],
  crashed: ['ui/index.html?crashed', ''],
  setup: ['ui/setup.html', ''], update: ['ui/setup.html?existing', ''], newer: ['ui/setup.html?newer=9.0.0', ''],
  ready: ['ui/setup.html', "document.getElementById('go').click()"], remove: ['ui/setup.html?mode=uninstall', ''],
};
const pages = some('pages', Object.keys(PAGES).join());

const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2', '.json': 'application/json', '.rs': 'text/plain; charset=utf-8' };
const server = createServer((q, r) => {
  try {
    const path = decodeURIComponent(new URL(q.url, 'http://x').pathname);
    if (path.includes('..')) throw 0;
    const body = readFileSync(new URL('.' + path, root));
    r.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' }).end(body);
  } catch { r.writeHead(404).end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const edge = spawn(join(process.env['ProgramFiles(x86)'], 'Microsoft/Edge/Application/msedge.exe'), ['--headless=new', '--disable-extensions', '--mute-audio', '--no-first-run', '--remote-debugging-port=0', `--user-data-dir=${mkdtempSync(join(tmpdir(), 'seikatsu-look-'))}`, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
process.on('exit', () => edge.kill());
const over = setTimeout(() => { console.log('FAIL too long'); edge.kill(); process.exit(1); }, 9 * 60000);
const browser = await new Promise((r) => { let said = ''; edge.stderr.on('data', (d) => { said += d; const m = said.match(/ws:\/\/127[^\s]+/); if (m) r(m[0]); }); });
const target = (await (await fetch(`http://${new URL(browser).host}/json`)).json()).find((t) => t.type === 'page');
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => { ws.onopen = r; });
let id = 0;
const waiting = new Map();
const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const errors = [];
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text);
  waiting.get(d.id)?.(d.result);
  waiting.delete(d.id);
};
const js = async (expression) => { const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
await send('Page.enable');
await send('Runtime.enable');

/** Runs in the page: what of its writing can't be read as it should. */
function faults() {
  const out = new Set(), name = (e) => e.id ? `#${e.id}` : `${e.tagName.toLowerCase()}.${e.className} in ${e.closest('[id]')?.id}`;
  const top = [...document.querySelectorAll('dialog[open]')].at(-1) ?? document;
  for (const e of top.querySelectorAll('button, h1, h2, p, b, span, summary, label, select, legend, li, i, em, div.about, div.english')) {
    if (!e.checkVisibility({ opacityProperty: false }) || e.closest('[aria-hidden=true], svg, pre, .note') || ![...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim())) continue;
    const text = e.textContent.trim().slice(0, 50), box = e.getBoundingClientRect(), style = getComputedStyle(e);
    if (!box.width) continue;
    const range = document.createRange(); range.selectNodeContents(e);
    const ink = range.getBoundingClientRect(), lines = new Set([...range.getClientRects()].map((r) => Math.round(r.bottom / 6))).size;
    if (style.overflow !== 'visible' && e.scrollWidth > e.clientWidth + 1 && style.overflowX !== 'auto') out.add(`cut off: ${name(e)} "${text}" ${e.clientWidth} of ${e.scrollWidth}`);
    if (e.matches('button, .state') && lines > 1 && !e.matches('.tile, .note')) out.add(`two lines: ${name(e)} "${text}"`);
    if (e.matches('button:not(.tile):not(.note)') && (ink.left < box.left - 1 || ink.right > box.right + 1)) out.add(`wider than its button: ${name(e)} "${text}"`);
    if (ink.right > innerWidth + 1 || ink.left < -1) out.add(`outside the window: ${name(e)} "${text}"`);
    const around = e.closest('#side, dialog, .tile, section, #crashed')?.getBoundingClientRect();
    if (around && (ink.right > around.right + 1 || ink.left < around.left - 1)) out.add(`outside its panel: ${name(e)} "${text}" by ${Math.round(Math.max(ink.right - around.right, around.left - ink.left))}`);
  }
  for (const t of top === document ? document.querySelectorAll('.tile .who') : []) {
    const boxes = ['.name', '.english', '.state'].map((s) => t.querySelector(s)).filter((e) => e?.textContent).map((e) => { const r = document.createRange(); r.selectNodeContents(e); return [e, r.getBoundingClientRect()]; });
    for (const [i, [a, x]] of boxes.entries()) for (const [b, y] of boxes.slice(i + 1)) if (Math.min(x.right, y.right) - Math.max(x.left, y.left) > 1 && Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top) > Math.min(x.height, y.height) * .4) out.add(`one over the other: "${a.textContent}" and "${b.textContent}"`);
    const last = boxes.at(-1), who = t.getBoundingClientRect();
    if (last && last[1].bottom > t.closest('.tile').getBoundingClientRect().bottom - 2) out.add(`below its tile: "${last[0].textContent}" ${who.bottom}`);
  }
  if (top === document) for (const s of ['#suite']) {
    const e = document.querySelector(s);
    if (e?.checkVisibility() && e.scrollHeight > e.clientHeight + 1) out.add(`has to be scrolled: ${s} by ${e.scrollHeight - e.clientHeight}`);
  }
  const pen = document.createElement('canvas').getContext('2d');
  for (const e of top.querySelectorAll('input[placeholder], select')) {
    if (!e.checkVisibility()) continue;
    const style = getComputedStyle(e), text = e.placeholder ?? e.selectedOptions[0]?.textContent;
    pen.font = style.font;
    const room = e.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - (e.matches('select') ? 18 : 0);
    if (pen.measureText(text).width > room) out.add(`cut off: ${name(e)} "${text}" ${Math.round(room)} of ${Math.round(pen.measureText(text).width)}`);
  }
  if (top.id === 'prefs' && !document.getElementById('reset-ask').checkVisibility() && top.scrollHeight > top.clientHeight + 1) out.add(`has to be scrolled: #prefs by ${top.scrollHeight - top.clientHeight}`);
  for (const r of top.querySelectorAll('.row')) if (r.checkVisibility() && r.scrollWidth > r.clientWidth + 1) out.add(`wider than its row: in ${r.closest('[id]')?.id}`);
  return [...out];
}
let bad = 0, seen = 0;
if (shots) mkdirSync(shots, { recursive: true });
for (const size of sizes) for (const theme of themes) for (const page of pages) for (const lang of langs) {
  const [path, act] = PAGES[page], setup = path.includes('setup.html'), [width, height] = setup ? [860, 540] : size.split('x').map(Number);
  if (setup && size !== sizes[0]) continue;
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: +option('scale', 1), mobile: false });
  errors.length = 0;
  await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/${path}${path.includes('?') ? '&' : '?'}still&version=${option('as', '0.1.0')}&theme=${theme}&${lang === 'long' ? 'long' : `lang=${lang}`}` });
  for (let i = 0; i < 100 && !(await js("!!document.documentElement?.classList.contains('ready') || !!document.getElementById('title')?.textContent").catch(() => false)); i++) await wait(50);
  await wait(300);
  await js(`{ ${act} }; document.fonts.ready.then(() => 1)`).catch((e) => errors.push(e.message));
  await wait(page === 'ready' ? 3200 : +option('wait', 700));
  const found = [...await js(`(${faults})()`), ...errors.map((e) => `error: ${e.slice(0, 200)}`)];
  seen++;
  bad += found.length;
  for (const f of found) console.log(`${size} ${theme} ${page} ${lang}: ${f}`);
  if (shots) writeFileSync(join(shots, `seikatsu ${lang} ${page}${themes.length > 1 ? ` ${theme}` : ''}${sizes.length > 1 ? ` ${size}` : ''}.png`), Buffer.from((await send('Page.captureScreenshot')).data, 'base64'));
}
console.log(`${seen} pages, ${bad} faults`);
clearTimeout(over);
await send('Browser.close').catch(() => {});
edge.kill();
server.close();
process.exit(bad ? 1 : 0);
