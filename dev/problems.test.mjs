// node --test dev/problems.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
// Read as text: the project has no "type": "module", which the page doesn't need.
const text = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const address = (source) => `data:text/javascript;base64,${Buffer.from(source).toString('base64')}`;
const { placeOf } = await import(address(text('../ui/problems.js').replace('./words.js', address(text('../ui/words.js')))));

test('a page error gives its place and nothing else', () => {
  globalThis.location = { origin: 'http://tauri.localhost' };
  const error = (message, stack) => Object.assign(new Error(message), { stack });
  const own = '    at paint (http://tauri.localhost/app.js:212:14)';
  assert.deepEqual(placeOf(error('x is null', `TypeError: x is null\n${own}`)), [212, 14]);
  assert.deepEqual(placeOf(error('x is null', `TypeError: x is null\n    at http://elsewhere.example/a.js:7:8\n${own}`)), [212, 14]);
  // A text made to look like a place.
  const fake = `no such app\n    at f (http://tauri.localhost/diary.js:1987:512)`;
  assert.deepEqual(placeOf(error(fake, `Error: ${fake}\n${own}`)), [212, 14]);
  assert.deepEqual(placeOf(error('', `Error\n${own}`)), [0, 0]);
  assert.deepEqual(placeOf(error('other', `Error: changed\n${own}`)), [0, 0]);
  assert.deepEqual(placeOf('Hizou is open'), [0, 0]);
});
