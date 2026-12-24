import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const source = (path) => readFileSync(new URL('../' + path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const main = source('src-tauri/src/main.rs');
const app = source('ui/app.js');

test('an elevated start stops before WebView, cleanup, settings and app discovery', () => {
  const startup = main.slice(main.indexOf('fn main()'), main.indexOf('if !webview2::ensure'));
  assert.match(startup, /if trouble::raised\(\) \{[^}]*return;/);
});

test('clearing a query also removes the old note previews', () => {
  const start = app.indexOf('let turn = 0;');
  const fields = { seek: { value: '' }, found: { textContent: 'paper lantern', replaceChildren() { this.textContent = ''; } } };
  runInNewContext(app.slice(start, app.indexOf('const forget =', start)) + '\nseek();', {
    $: id => fields[id], clearTimeout, paintDetail() {}, found: {},
  });
  assert.equal(fields.found.textContent, '');
});

test('only a complete check says everything is up to date', () => {
  const state = [/^const current = .*$/m, /^const suite = .*$/m, /^const onTray = .*$/m].map((l) => app.match(l)[0]).join('\n') + '\n' + app.slice(app.indexOf('function paintSuite()'), app.indexOf('/** Release notes'));
  const render = ({ complete, latest = '1.0.0', checking = false, more = false, tray = 'apps' }) => {
    const nodes = { crest: { dataset: {}, classList: { toggle() {} } }, trays: { children: [] } };
    const apps = [{ id: 'demo', here: true, installed: '1.0.0', latest }];
    if (more) apps.push({ id: 'other', here: false, installed: null, latest: '2.0.0' });
    apps.push({ id: 'small', extra: true, name: 'Small', here: false, installed: null, latest: '1.0.0' });
    runInNewContext(state + '\npaintSuite();', {
      $: id => nodes[id] ??= {}, checking, tray, crest() {}, now: () => ({ id: 'royal' }),
      picked: new Set(), updates: () => [], yours: () => [], working: () => false,
      view: { asked: 1, complete, apps },
    });
    return `${nodes.headline.textContent} / ${nodes.subline.textContent}`;
  };
  // Every answer came and every version matched: it is true, so it is said.
  assert.match(render({ complete: true }), /here and up to date/);
  assert.match(render({ complete: true, more: true }), /^Everything is up to date/);
  // A small tool that isn't here doesn't make the suite incomplete, and has its own words.
  assert.match(render({ complete: true, tray: 'extras' }), /^Extras/);
  // Still checking, an incomplete check, or a version that couldn't be compared: neutral words.
  for (const s of [render({ complete: true, checking: true }), render({ complete: false }), render({ complete: true, latest: null }),
                   render({ complete: false, more: true }), render({ complete: true, checking: true, more: true }), render({})]) {
    assert.doesNotMatch(s, /up to date/, s);
  }
});

test('a failed setup restores choices and a way to cancel removal', async () => {
  const s = source('ui/setup.js');
  for (const removing of [false, true]) {
    const nodes = { desk: {}, no: {}, desktop: {}, go: { focus() {} } };
    await runInNewContext(s.slice(s.indexOf('let step'), s.indexOf("$('go').addEventListener")) + '\ngo();', {
      $: id => nodes[id] ??= { append() {} }, say() {}, info: { dir: 'Example', mode: removing ? 'uninstall' : 'install' },
      removing, document: { createElement() {} }, call: async () => { throw Error('disk'); }, bloom() {},
    });
    assert.equal(nodes[removing ? 'no' : 'desk'].hidden, false);
  }
});

test('an older setup offers no button', () => {
  const s = source('ui/setup.js'), start = s.indexOf("if (removing) say('Remove Seikatsu?'");
  for (const [newer, button] of [[null, 'Update'], ['9.0.0', undefined]]) {
    const nodes = {}, said = [];
    runInNewContext(s.slice(start, s.indexOf('async function go()')), { $: id => nodes[id] ??= {}, say: (...a) => said.push(a), removing: false, info: { existing: true, newer, version: '1.0.0' } });
    assert.equal(said.length, 1);
    assert.equal(said[0][2], button);
  }
});

test('the setup says what could not be done although Seikatsu is in place', async () => {
  const s = source('ui/setup.js');
  for (const left of ['', 'No shortcut on the desktop.']) {
    const nodes = { desk: {}, no: {}, desktop: {}, go: { focus() {} } }, said = [];
    await runInNewContext(s.slice(s.indexOf('let step'), s.indexOf("$('go').addEventListener")) + '\ngo();', {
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
    call: async () => true, win: { close: () => exits++ }, toast: () => count++, performance: { now: () => now },
  });
  await clicks['win-close']();
  now += 10000;
  await clicks['win-close']();
  assert.deepEqual([count, exits], [2, 0]);
  now += 1000;
  await clicks['win-close']();
  assert.equal(exits, 1);
});
