// Starts a test build of Seikatsu in every language, with a folder of its own, and changes the language in Preferences.
// python Security/fast/desk.py --seconds 200 node dev/languages.e2e.mjs <seikatsu.exe> <an empty folder>
// It opens, closes, installs and removes no app, and asks GitHub nothing.
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';

const [exe, folder] = process.argv.slice(2).map((p) => resolve(p));
const settings = join(folder, 'settings.json');
mkdirSync(folder, { recursive: true });
const table = (lang) => JSON.parse(readFileSync(new URL(`../src-tauri/lang/${lang}.json`, import.meta.url), 'utf8'));
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const freePort = () => new Promise((r) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => r(port)); }); });
let failed = 0;
const ok = (name, good, more = '') => { if (!good) failed++; console.log(good ? 'ok  ' : 'FAIL', name, good ? '' : JSON.stringify(more)); };

async function run() {
  const port = await freePort();
  const child = spawn(exe, [], { env: { ...process.env, SEIKATSU_DATA: folder, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }, stdio: 'ignore' });
  const gone = new Promise((r) => child.on('exit', r));
  let page;
  for (let i = 0; i < 80 && !page; i++) { await wait(250); try { page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((p) => p.type === 'page' && p.url.includes('tauri.localhost')); } catch {} }
  if (!page) { child.kill(); throw Error('no window'); }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => { ws.onopen = r; });
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); waiting.delete(d.id); };
  const js = async (expression) => {
    const r = await new Promise((done) => { waiting.set(++id, done); ws.send(JSON.stringify({ id, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } })); });
    if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails).slice(0, 300));
    return r.result.value;
  };
  for (let i = 0; i < 80 && !(await js("!!document.documentElement?.classList.contains('ready')")); i++) await wait(150);
  /** What the page itself says, what it says about an app, and what Rust answers. */
  const said = () => js(`(async () => { const p = document.getElementById('prefs-open'); return {
    lang: document.documentElement.lang, page: p.textContent, close: document.getElementById('win-close').ariaLabel,
    app: document.querySelector('#grid [data-id=tenki] .english').textContent,
    rust: await window.__TAURI__.core.invoke('open', { id: 'nothing', settings: false }).then(() => '', String) }; })()`);
  const close = async () => { js("document.getElementById('win-close').click()").catch(() => {}); const how = await Promise.race([gone, wait(9000).then(() => { child.kill(); return 'late'; })]); await wait(500); return how; };
  return { js, said, close };
}
const expected = (lang) => {
  const t = lang === 'en' ? {} : table(lang), tr = (k) => t[k] ?? k;
  return JSON.stringify({ lang: lang === 'zh' ? 'zh-Hans' : lang, page: tr('Preferences'), close: tr('Close'), app: tr('Weather'), rust: tr('Unknown app.') });
};
const write = (language) => writeFileSync(settings, JSON.stringify({ checkOnOpen: false, opening: false, motion: false, theme: 'lacquer', royal: true, language }));

for (const lang of ['en', 'de', 'es', 'ru', 'zh', 'ja', 'ko']) {
  write(lang);
  const a = await run(), said = JSON.stringify(await a.said());
  ok(`starts in ${lang}`, said === expected(lang), said);
  ok(`${lang} closes`, (await a.close()) === 0);
}
// A damaged one is Windows' language, and the theme is still there.
write({ not: 'a language' });
let a = await run();
const windows = (await a.said()).lang;
ok('a damaged language is the one of Windows', ['en', 'de', 'es', 'ru', 'zh-Hans', 'ja', 'ko'].includes(windows) && (await a.js("document.getElementById('prefs-open').click(), document.getElementById('p-lang').value")) === '', windows);
ok('and costs no other preference', (await a.js('document.documentElement.dataset.theme')) === 'lacquer');
// Chosen in Preferences: at once, and kept.
const choose = (lang) => a.js(`(() => { const s = document.getElementById('p-lang'); s.value = '${lang}'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
for (const lang of ['ja', 'de']) {
  await choose(lang);
  await wait(1200);
  const said = JSON.stringify(await a.said());
  ok(`changes to ${lang} at once`, said === expected(lang), said);
  ok('and writes it down', JSON.parse(readFileSync(settings, 'utf8')).language === lang);
}
await a.close();
a = await run();
const again = JSON.stringify(await a.said());
ok('the choice is still there at the next start', again === expected('de'), again);
await a.js("document.getElementById('prefs-open').click()");
await choose('');
await wait(1200);
ok('back to the language of Windows', (await a.said()).lang === windows);
await a.close();
console.log(failed ? `${failed} failed` : 'all fine');
process.exit(failed ? 1 : 0);
