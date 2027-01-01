// Stands in for Rust in a plain browser, with made-up state. Serve the project folder and open
// ui/index.html (?fresh: nothing installed, ?all: the whole set) or ui/setup.html (?mode=uninstall).
// ?lang=de shows a language, ?long makes every text 40 % longer.
import { tr } from '../ui/words.js';
const q = new URLSearchParams(location.search);
const rust = await (await fetch('/src-tauri/src/catalog.rs')).text();
const apps = [...rust.split('pub const APPS')[1].split('pub const HUB')[0].matchAll(/App \{\s+id: "(\w+)", kanji: "([^"]+)", name: "([^"]+)", english: "([^"]+)",\s+about: "([^"]+)",([\s\S]*?)\.\.BASE/g)].map(([, id, kanji, name, english, about, rest]) => ({
  id, kanji, name, english, about, repo: rest.match(/repo: Some\("([^"]+)/)?.[1] ?? null, note: rest.match(/note: "([^"]+)/)?.[1] ?? '', hand: /by_hand: true/.test(rest), tray: (rest.match(/tray: Tray::(\w+)/)?.[1] ?? 'Apps').toLowerCase(), admin: /admin: true/.test(rest), later: (rest.match(/later: (\d+)/)?.[1] ?? 0) * 1048576,
}));
const here = q.has('fresh') ? [] : q.has('all') ? apps.map((a) => a.id) : ['hizou', 'doga', 'ongaku', 'gazou', 'shorui', 'katsudo', 'tasogare', 'zakki'];
const old = q.has('fresh') || q.has('all') || q.has('current') ? [] : ['ongaku', 'katsudo'];
for (const a of apps) {
  Object.assign(a, { checked: 1797334800, here: here.includes(a.id), update: old.includes(a.id), latest: a.repo && '1.2.0', size: a.repo ? (a.name.length * 7 + 3) * 1048576 : 0, settings: true, searches: a.id === 'zakki', removable: true, notes: '## New\n- **Faster** opening\n- A `quiet` fix for [long names](x)', date: '' });
  a.lost = (q.get('lost') ?? '').split(',').includes(a.id); // ?lost=tenki,saihai: Windows has no entry for them
  a.clicks = /repairs_by_click: true/.test(rust.split(`id: "${a.id}"`)[1].split('..BASE')[0]);
  a.installed = a.here ? (a.update ? '1.1.0' : '1.2.0') : null;
}
const LANGUAGES = ['de', 'es', 'ru', 'zh', 'ja', 'ko'];
const file = (lang) => fetch(`/src-tauri/lang/${lang}.json`).then((r) => r.json());
const prefs = { language: q.get('lang') ?? '', checkOnOpen: true, opening: !q.has('still'), motion: true, quietArt: false, theme: q.get('theme') ?? 'royal', paths: {} };
const longer = (text) => {
  const plain = text.replace(/\{\w+\}/g, ''), more = Math.ceil(plain.length * .4);
  return text + (plain.includes(' ') ? ' ' : '') + plain.toLowerCase().slice(0, more).trim();
};
async function words() {
  const lang = LANGUAGES.includes(prefs.language) ? prefs.language : 'en', en = await file('en');
  if (!q.has('long')) return { lang, table: lang === 'en' ? {} : await file(lang), en };
  const table = {};
  for (const key of Object.keys(await file('de'))) table[key] = en[key]?.map(longer) ?? longer(key.split('||')[0]);
  return { lang: 'de', table, en }; // with the layout for long words
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let hear = () => {}, running = 0, turn = Promise.resolve();
async function job(id) {
  const a = apps.find((x) => x.id === id), tell = (phase, pct = 1, error = null) => hear({ payload: { id, phase, pct, error } });
  running++;
  for (let p = 0; p < 1; p += .02 + Math.random() * .03) { tell('downloading', p); await wait(70); }
  tell('checking'); await wait(200); tell('ready');
  if (a.hand) { await wait(2500); running--; return tell('yours'); }
  await (turn = turn.then(async () => { tell('installing'); await wait(1400); }));
  running--;
  if (q.get('fail') === id) return tell('failed', 1, tr("The download doesn't match GitHub's checksum, so nothing was run."));
  if (q.get('open') === id) return tell('open');
  Object.assign(a, { here: true, update: false, lost: false, installed: a.latest });
  tell('done');
}
const api = {
  words,
  view: () => ({ protected: q.has('unreadable'), version: q.get('version') ?? '0.1.0', hubUpdate: null, asked: 0, complete: !q.has('incomplete'), free: +(q.get('free') ?? 90000) * 1048576, prefs, apps: apps.filter((a) => a.here || a.repo).map((a) => ({ ...a, english: tr(a.english), about: tr(a.about), note: a.note && tr(a.note) })) }),
  check: () => wait(900), start: ({ ids }) => void ids.forEach(job), busy: () => running > 0, close_app: () => true,
  find_notes: async ({ words }) => [['Kyoto in March', 'Buy green tea near the station'], ['Shopping', 'Tea, rice, light bulbs'], ['Diary', '', true], ['Ideas', 'A tea timer that only counts time away from the screen']]
    .filter(([t, x]) => words.toLowerCase().split(' ').every((w) => (t + x).toLowerCase().includes(w))).map(([title, text, locked = false], i) => ({ title, text, path: `C:\\Notes\\${i}.md`, line: 1, locked })),
  set_prefs: (p) => void Object.assign(prefs, p),
  reset_prefs: () => {
    if (q.has('blocked')) throw tr('The file is still in use or unavailable. Nothing was replaced.');
    q.delete('unreadable');
    Object.assign(prefs, { checkOnOpen: true, opening: true, motion: true, quietArt: false, theme: 'royal', language: '' });
  },
  setup_info: () => ({ mode: q.get('mode') ?? 'install', version: q.get('version') ?? '0.1.0', existing: q.has('existing'), newer: q.get('newer'), desktop: true, theme: prefs.theme, dir: 'C:\\Users\\you\\AppData\\Local\\Programs\\Seikatsu' }),
  setup_run: async () => { await wait(500); return q.get('left') ?? ''; },
  problem_log: () => ({ ...log, list: log.list.map((p) => ({ ...p, place: tr(p.place), what: tr(p.what), fix: tr(p.fix), detail: p.detail && tr('Windows error {n}', { n: 112 }) })) }), clear_problems: () => { Object.assign(log, { list: [], report: '' }); return true; }, record_problems: ({ on }) => { Object.assign(log, { on, list: [], report: '' }); return true; },
  ended_badly: () => q.has('crashed'), page_problem: () => {},
};
// ?problems: a list to look at
const entry = (code, place, what, fix, detail = '', times = 1) => ({ when: '2026-12-13 08:15', version: '0.6.0', place, what, fix, code, detail, spot: 'jobs.rs 66', times });
const log = { on: true, kept: !q.has('admin'), report: '', list: [] };
if (q.has('problems')) {
  log.list = [entry(21, 'Downloading', "A download couldn't be saved or read again.", "Check that the disk isn't full, and close a setup that is still open. An antivirus may also have taken the file away.", 'Windows error 112', 2), entry(10, 'Asking GitHub', "GitHub couldn't be reached.", 'Check the internet connection, then try again.')];
  log.report = `Problem log of the Seikatsu Suite\nNo names of your files or folders, and nothing you typed.\n\n${log.list.map((p) => `${p.when} | Seikatsu 0.6.0 | ${p.place} | ${p.what} | code ${p.code} | ${p.detail || '-'} | ${p.spot} | ${p.times}x`).join('\n')}`;
}
const win = new Proxy({}, { get: (_, k) => (k === 'then' ? undefined : async () => {}) });
export default { core: { invoke: async (c, a) => api[c]?.(a) }, window: { getCurrentWindow: () => win }, event: { listen: async (_, f) => void (hear = f) } };
