import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const source = (path) => readFileSync(new URL('../' + path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const main = source('src-tauri/src/main.rs');
const app = source('ui/app.js');
// The words of the page, in English until a test learns another language.
const address = (text) => `data:text/javascript;base64,${Buffer.from(text).toString('base64')}`, WORDS = address(source('ui/words.js'));
const { learn, LANGUAGES, ...words } = await import(WORDS);
const table = (lang) => JSON.parse(source(`src-tauri/lang/${lang}.json`));
const speak = (lang) => {
  globalThis.document = { documentElement: {}, querySelectorAll: () => [] };
  learn({ lang, table: lang === 'en' ? {} : table(lang), en: table('en') });
};
speak('en');

test('an elevated start stops before WebView, cleanup, settings and app discovery', () => {
  const startup = main.slice(main.indexOf('fn main()'), main.indexOf('if !webview2::ensure'));
  assert.match(startup, /if trouble::raised\(\) \{[^}]*return;/);
});

test('the place of the window is kept each time it is left, but only its X counts as closing', () => {
  const events = main.slice(main.indexOf('.run(move |app, event|'), main.indexOf('if let tauri::RunEvent::Exit = event'));
  assert.match(events, /WindowEvent::Focused\(false\)[^{]*, \.\. \}[\s\S]*placement::remember\(app\);/);
  assert.match(events, /if matches!\(&event, tauri::RunEvent::WindowEvent \{ event: tauri::WindowEvent::CloseRequested \{ \.\. \}, \.\. \}\) \{\s*closing\(\);/);
});

test('clearing a query also removes the old note previews', () => {
  const start = app.indexOf('let turn = 0;');
  const fields = { seek: { value: '' }, found: { textContent: 'paper lantern', replaceChildren() { this.textContent = ''; } } };
  runInNewContext(app.slice(start, app.indexOf('const forget =', start)) + '\nseek();', { ...words,
    $: id => fields[id], clearTimeout, paintDetail() {}, found: {},
  });
  assert.equal(fields.found.textContent, '');
});

test('only a complete check says everything is up to date', () => {
  const state = [/^const current = .*$/m, /^const suite = .*$/m, /^const onTray = .*$/m].map((l) => app.match(l)[0]).join('\n') + '\n' + app.slice(app.indexOf('function paintSuite()'), app.indexOf('/** Release notes'));
  const render = ({ complete, latest = '1.0.0', checking = false, more = false, tray = 'apps' }) => {
    const nodes = { crest: { dataset: {}, classList: { toggle() {} } }, trays: { children: [] } };
    const apps = [{ id: 'demo', tray: 'apps', here: true, installed: '1.0.0', latest }];
    if (more) apps.push({ id: 'other', tray: 'apps', here: false, installed: null, latest: '2.0.0' });
    apps.push({ id: 'small', tray: 'extras', name: 'Small', here: false, installed: null, latest: '1.0.0' });
    runInNewContext(state + '\npaintSuite();', { ...words,
      $: id => nodes[id] ??= {}, checking, tray, own: null, crest() {}, now: () => ({ id: 'royal' }),
      picked: new Set(), updates: () => [], repairs: () => [], broken: () => false, yours: () => [], working: () => false,
      view: { asked: 1, complete, apps },
    });
    return `${nodes.headline.textContent} / ${nodes.subline.textContent}`;
  };
  // Every answer came and every version matched: it is true, so it is said.
  assert.match(render({ complete: true }), /here and up to date/);
  assert.match(render({ complete: true, more: true }), /^Everything is up to date/);
  // A small tool that isn't here doesn't make the suite incomplete, and has its own words.
  assert.match(render({ complete: true, tray: 'extras' }), /^Extras/);
  assert.match(render({ complete: true, tray: 'desktop' }), /^Your desktop/);
  // Still checking, an incomplete check, or a version that couldn't be compared: neutral words.
  for (const s of [render({ complete: true, checking: true }), render({ complete: false }), render({ complete: true, latest: null }),
                   render({ complete: false, more: true }), render({ complete: true, checking: true, more: true }), render({})]) {
    assert.doesNotMatch(s, /up to date/, s);
  }
});

test("Seikatsu's own update shows how far it is, and nothing else begins meanwhile", () => {
  const nodes = { crest: { dataset: {}, classList: { toggle() {} } }, trays: { children: [] } }, calls = [];
  let hear, busy = false;
  const context = { ...words,
    $: id => nodes[id] ??= {}, checking: false, tray: 'apps', own: null, crest() {}, now: () => ({ id: 'royal' }), jobs: new Map(), picked: new Set(),
    updates: () => [], repairs: () => [], broken: () => false, yours: () => [], working: () => busy, current: () => true, onTray: () => context.view.apps, suite: () => context.view.apps, plural: (n) => `${n}`,
    view: { hubUpdate: '2.0.0', apps: [{ id: 'demo', name: 'Demo', here: true }] }, WORKING: ['queued', 'downloading', 'checking', 'ready', 'installing'],
    toast: (t) => calls.push(t), call: (...a) => calls.push(a), attempt() {}, paint() {}, T: { event: { listen: (_, f) => { hear = f; } } },
  };
  runInNewContext(app.slice(app.indexOf('function paintSuite()'), app.indexOf('/** Release notes')) + app.slice(app.indexOf('function get(ids, sure'), app.indexOf('/** Shown before a big')) + app.slice(app.indexOf("T.event.listen('job'"), app.indexOf('function setupApproval')) + '\npaintSuite();', context);
  const said = (phase, pct, error = null) => { hear({ payload: { id: 'seikatsu', phase, pct, error } }); return [nodes.check.textContent, nodes.check.disabled, nodes['main-act'].disabled]; };
  assert.equal(nodes.check.textContent, 'Update Seikatsu to 2.0.0');
  assert.deepEqual(said('downloading', .42), ['Updating Seikatsu, 42%', true, true]);
  context.get(['demo']);
  assert.equal(calls.length, 1);
  assert.match(calls[0], /updating itself/);
  busy = true;
  context.jobs.set('demo', { phase: 'installing' });
  assert.equal(said('ready', 1)[0], 'Seikatsu updates next');
  assert.equal(nodes.check.hidden, false);
  // A setup that takes long says so.
  assert.equal(nodes.subline.textContent, 'This takes a moment.');
  context.jobs.set('demo', { phase: 'installing', error: 'This takes longer than usual.' });
  context.paintSuite();
  assert.equal(nodes.subline.textContent, 'This takes longer than usual.');
  busy = false;
  assert.deepEqual(said('failed', 1, 'No.'), ['Update Seikatsu to 2.0.0', false, false]);
  assert.equal(calls[1], 'No.');
});

test('an answer that comes too late does not replace a newer one', async () => {
  const waiting = [], context = { ...words, view: { apps: [] }, call: () => new Promise((r) => waiting.push(r)), $: () => ({ value: '' }), found: null, forget() {}, picked: new Set(), jobs: new Map(), paint() {} };
  runInNewContext(app.slice(app.indexOf('let asked = 0;'), app.indexOf('async function check(force)')), context);
  const both = [context.refresh(), context.refresh()];
  waiting[1]({ apps: [], is: 'new' });
  await both[1];
  waiting[0]({ apps: [], is: 'old' });
  await both[0];
  assert.equal(context.view.is, 'new');
});

test('the list before a download comes from 200 MB on, or when an administrator is needed', async () => {
  const { plan } = await import(address(source('ui/list.js').replace('./words.js', WORDS)));
  const MB = 1048576, a = (more) => ({ name: 'Demo', size: 10 * MB, later: 0, here: false, hand: false, admin: false, ...more });
  assert.equal(plan([a()]).ask, false);
  assert.equal(plan([a({ size: 199 * MB })]).ask, false);
  assert.equal(plan([a({ size: 150 * MB }), a({ size: 50 * MB })]).ask, true);
  assert.equal(plan([a(), a({ admin: true })]).ask, true);
  // What a new installation fetches by itself counts, but not when the app is only updated.
  const pianos = plan([a({ later: 1536 * MB })]);
  assert.equal(pianos.ask, true);
  assert.match(pianos.rows[0].how, /1\.5 GB more/);
  assert.match(pianos.sum, /1\.5 GB/);
  assert.equal(plan([a({ later: 1536 * MB, here: true })]).ask, false);
  assert.deepEqual(plan([a({ here: true }), a({ hand: true }), a({ admin: true, hand: true })]).rows.map((r) => [r.how, r.size, r.admin]),
    [['Updates by itself.', '10 MB', false], ['You start its setup yourself.', '10 MB', false], ['You start its setup yourself.', '10 MB', true]]);
  const unknown = plan([a({ size: 0, admin: true }), a()]);
  assert.equal(unknown.rows[0].size, 'size not known');
  assert.match(unknown.sum, /at least 10 MB/);
  assert.equal(plan([a({ size: 300 * MB })], 1000 * MB).tight, '');
  assert.equal(plan([a({ size: 300 * MB })], null).tight, '');
  assert.match(plan([a({ size: 300 * MB })], 100 * MB).tight, /Only 100 MB are free/);
});

test('nothing starts before the list is answered, and "Not now" changes nothing', () => {
  const calls = [], node = () => ({ listeners: {}, addEventListener(t, f) { this.listeners[t] = f; }, replaceChildren() {}, close() { this.open = false; }, showModal() { this.open = true; } }), nodes = {};
  const context = { ...words, $: (id) => nodes[id] ??= node(), own: null, plan: () => ({ ask: true, rows: [], sum: '', tight: '' }), view: { apps: [{ id: 'demo' }] }, picked: new Set(['demo']), jobs: new Map(),
    paint() {}, attempt() {}, make() {}, call: (...c) => calls.push(c) };
  runInNewContext(app.slice(app.indexOf('function get(ids, sure'), app.indexOf("T.event.listen('job'")), context);
  context.get(['demo']);
  assert.equal(nodes.list.open, true);
  nodes['list-no'].listeners.click();
  assert.deepEqual([nodes.list.open, calls.length, context.picked.size, context.jobs.size], [false, 0, 1, 0]);
  context.get(['demo']);
  nodes['list-yes'].onclick();
  assert.deepEqual([nodes.list.open, calls.length, context.picked.size, context.jobs.size], [false, 1, 0, 1]);
});

test('a failed setup restores choices and a way to cancel removal', async () => {
  const s = source('ui/setup.js');
  for (const removing of [false, true]) {
    const nodes = { desk: {}, no: {}, desktop: {}, go: { focus() {} } };
    await runInNewContext(s.slice(s.indexOf('let step'), s.indexOf("$('go').addEventListener")) + '\ngo();', { ...words,
      $: id => nodes[id] ??= { append() {} }, say() {}, info: { dir: 'Example', mode: removing ? 'uninstall' : 'install' },
      removing, document: { createElement() {} }, call: async () => { throw Error('disk'); }, bloom() {},
    });
    assert.equal(nodes[removing ? 'no' : 'desk'].hidden, false);
  }
});

test('an older setup offers no button', () => {
  const s = source('ui/setup.js'), start = s.indexOf("if (removing) say(tr('Remove Seikatsu?')");
  for (const [newer, button] of [[null, 'Update'], ['9.0.0', undefined]]) {
    const nodes = {}, said = [];
    runInNewContext(s.slice(start, s.indexOf('async function go()')), { ...words, $: id => nodes[id] ??= {}, say: (...a) => said.push(a), removing: false, info: { existing: true, newer, version: '1.0.0' } });
    assert.equal(said.length, 1);
    assert.equal(said[0][2], button);
  }
});

test('the setup says what could not be done although Seikatsu is in place', async () => {
  const s = source('ui/setup.js');
  for (const left of ['', 'No shortcut on the desktop.']) {
    const nodes = { desk: {}, no: {}, desktop: {}, go: { focus() {} } }, said = [];
    await runInNewContext(s.slice(s.indexOf('let step'), s.indexOf("$('go').addEventListener")) + '\ngo();', { ...words,
      $: id => nodes[id] ??= { append() {} }, say: (...a) => said.push(a), info: { dir: 'Example', mode: 'install' }, removing: false, gold: { burst() {} },
      document: { createElement() {}, body: { classList: { add() {} } } }, call: async () => left, bloom() {},
    });
    assert.equal(said.at(-1)[0], 'Seikatsu is ready');
    assert.equal(said.at(-1)[1], left || 'Open it and choose your apps.');
  }
});

test('a warning for an earlier job does not consent to closing a later job', async () => {
  const clicks = {};
  let count = 0, exits = 0, now = 100;
  runInNewContext(app.slice(app.indexOf("$('win-min')"), app.indexOf("addEventListener('keydown', (e) => {\n  const asking")), {
    $: id => ({ addEventListener: (_, f) => { clicks[id] = f; } }),
    ...words, call: async () => true, win: { close: () => exits++ }, toast: () => count++, performance: { now: () => now },
  });
  await clicks['win-close']();
  now += 10000;
  await clicks['win-close']();
  assert.deepEqual([count, exits], [2, 0]);
  now += 1000;
  await clicks['win-close']();
  assert.equal(exits, 1);
});

test('a number takes the form its language has for it', () => {
  speak('ru');
  assert.deepEqual([1, 2, 5, 11, 12, 21, 22, 111].map((n) => words.count('{n} notes', n)),
    ['1 заметка', '2 заметки', '5 заметок', '11 заметок', '12 заметок', '21 заметка', '22 заметки', '111 заметок']);
  speak('ja');
  assert.deepEqual([1, 2].map((n) => words.count('{n} notes', n)), ['1件のメモ', '2件のメモ']);
  assert.equal(words.sentences('あ。', '', 'い。'), 'あ。い。');
  speak('zh');
  assert.equal(words.names(['A', 'B', 'C']), 'A、B 和 C');
  speak('de');
  assert.deepEqual([0, 1, 2].map((n) => words.count('{n} notes', n)), ['0 Notizen', '1 Notiz', '2 Notizen']);
  assert.equal(words.amount(1536 * 1048576), '1,5 GB');
  assert.equal(words.names(['A', 'B', 'C']), 'A, B und C');
  assert.match(words.day(new Date(2026, 11, 23)), /^23\. Dez/);
  speak('en');
  assert.deepEqual([1, 2].map((n) => words.count('{n} notes', n)), ['1 note', '2 notes']);
  assert.equal(words.tr('Update||button'), 'Update');
});

test('what is put into a text is never looked at again, and a missing text stays English', () => {
  assert.equal(words.tr('{app} is still there.', { app: '{app} $& {why}' }), '{app} $& {why} is still there.');
  speak('de');
  assert.equal(words.tr('Nobody translated this, {name}.', { name: 'Kura' }), 'Nobody translated this, Kura.');
  speak('en');
});

test('the page offers the languages that Rust knows, and only complete ones', () => {
  const rust = source('src-tauri/src/words.rs');
  const all = Object.keys(table('de')).join();
  for (const [lang, name] of LANGUAGES) {
    assert.match(rust, new RegExp(`"${lang}"`));
    assert.ok(name);
    if (lang !== 'en') assert.equal(Object.keys(table(lang)).join(), all);
  }
});

test('a screen reader is told what Preferences are in one sentence, not all that is in them', () => {
  const open = app.slice(app.indexOf("$('prefs-open').addEventListener"), app.indexOf("$('prefs').showModal()"));
  const [, broken, usual] = open.match(/\$\('prefs'\)\.setAttribute\('aria-describedby', view\.protected \? '([\w-]+)' : '([\w-]+)'\)/);
  const page = source('ui/index.html'), prefs = page.slice(page.indexOf('<dialog id="prefs"'), page.indexOf('<dialog id="problems"'));
  for (const id of [broken, usual]) assert.match(prefs, new RegExp(`<p id="${id}"`));
});

test('an app that Windows has forgotten is offered a repair, and an update comes before it', () => {
  const line = (name) => app.match(new RegExp(`^const ${name} = .*$`, 'm'))[0];
  const ask = (apps, jobs = new Map()) => runInNewContext(`${line('broken')}\n${line('updates')}\n${line('repairs')}\n({ updates: updates().map((a) => a.id).join(), repairs: repairs().map((a) => a.id).join() })`, { view: { apps }, jobs });
  const paper = { id: 'paper', here: true, lost: true, update: false }, ink = { id: 'ink', here: true, lost: true, update: true }, well = { id: 'well', here: true, lost: false, update: false };
  assert.deepEqual({ ...ask([paper, ink, well]) }, { updates: 'ink', repairs: 'paper' });
  // Its setup is waiting for the person already: not offered a second time.
  assert.equal(ask([paper], new Map([['paper', { phase: 'yours' }]])).repairs, '');
  assert.match(app, /if \(repairs\(\)\.length\) return get\(repairs\(\)/);
});
