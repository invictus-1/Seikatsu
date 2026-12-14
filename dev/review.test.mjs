import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const source = (path) => readFileSync(new URL('../' + path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const main = source('src-tauri/src/main.rs');
const app = source('ui/app.js');

test('the removal action only directs people to the Windows app list', () => {
  const remove = main.slice(main.indexOf('fn remove('), main.indexOf('/// Opens a page'));
  assert.ok(remove.includes('"ms-settings:appsfeatures"'));
  assert.ok(!/raw_arg|Command::new|split_command/.test(remove));
  assert.ok(remove.includes('shell_open(removal_target(&found)?'));
  assert.ok(!main.includes('.raw_arg('));
});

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

test('a missing or incomplete check never promises all apps are current', () => {
  const state = app.slice(app.indexOf('function paintSuite()'), app.indexOf('/** Release notes'));
  const nodes = { crest: { dataset: {}, classList: { toggle() {} } } };
  const render = (asked, latest, checking) => {
    runInNewContext(state + '\npaintSuite();', {
      $: id => nodes[id] ??= {}, checking, crest() {}, now: () => ({ id: 'royal' }),
      picked: new Set(), updates: () => [], yours: () => [], working: () => false,
      view: { asked, apps: [{ id: 'demo', here: true, installed: '1.0.0', latest }] },
    });
    return nodes.subline.textContent;
  };
  for (const s of [render(0, null, false), render(1, '1.0.0', true)]) assert.doesNotMatch(s, /up to date/);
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
