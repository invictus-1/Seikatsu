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
