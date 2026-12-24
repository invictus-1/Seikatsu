// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// The problem log (src-tauri/src/problems.rs) in the window: the Problems page, the notice after a crash, and errors in
// the page itself. Those are noted as a line and a column of Seikatsu's own code, never with their text.

import { count, day, tr } from './words.js';

const $ = (id) => document.getElementById(id);
const make = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls ?? '', textContent: text ?? '' });

/** The line and column where an error started, from its stack. The text in front is cut off first, and only places in
 *  Seikatsu's own files count. */
export function placeOf(error) {
  if (!(error instanceof Error) || typeof error.stack !== 'string' || !error.message) return [0, 0];
  const at = error.stack.indexOf(error.message);
  if (at < 0) return [0, 0]; // can't tell the text from the places
  const n = (x) => (Number(x) < 1e9 ? Number(x) : 0);
  for (const call of error.stack.slice(at + error.message.length).split('\n').slice(1)) {
    const m = /^\s+at (?:.* \()?(https?:\/\/[^\s()]+?):(\d+):(\d+)\)?$/.exec(call);
    if (m && m[1].startsWith(`${location.origin}/`)) return [n(m[2]), n(m[3])];
  }
  return [0, 0];
}

export function watchPage(call) {
  let left = 40; // plenty to see what's wrong. An error on every frame mustn't keep Seikatsu busy.
  const note = (error) => {
    if (!(error instanceof Error) || left-- <= 0) return;
    const [line, column] = placeOf(error);
    call('page_problem', { line, column }).catch(() => {});
  };
  // Files that don't load, and the browser's remarks about measuring late, come without an error.
  addEventListener('error', (e) => note(e.error));
  // Anything else thrown is an answer from Seikatsu's other half, which notes what is worth it.
  addEventListener('unhandledrejection', (e) => note(e.reason));
}

/** "2026-12-12 16:40" as "12 Dec 16:40". */
function told(when) {
  const [y, m, d, h, min] = when.split(/\D/).map(Number);
  return `${day(new Date(y, m - 1, d))} ${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}`;
}

export function problems(call) {
  const box = $('problems');
  let report = '';

  function paint(log) {
    ({ report } = log);
    const some = log.list.length > 0;
    $('problems-none').textContent = !log.kept ? tr('Seikatsu runs as administrator now, and keeps no list then.') : some ? '' : log.on ? tr('The list is empty.') : tr('Recording is off.');
    $('problems-list').replaceChildren(...log.list.map((p) => {
      const li = make('li'), head = make('div', 'problem-head');
      head.append(make('b', '', p.place), make('span', 'small', p.times > 1 ? count('{when}, {n} times', p.times, { when: told(p.when) }) : told(p.when)));
      li.append(head, make('p', '', p.what), make('p', 'fix', p.fix), make('p', 'small', [tr('code {n}', { n: p.code }), p.detail, p.spot, `Seikatsu ${p.version}`].filter(Boolean).join(' · ')));
      return li;
    }));
    $('problems-report').textContent = report;
    for (const id of ['problems-list', 'problems-whole', 'problems-copy', 'problems-clear']) $(id).hidden = !some;
    $('problems-keep').hidden = !log.kept;
    $('problems-on').checked = log.on;
  }
  const say = (text) => { $('problems-said').textContent = text; };
  const read = () => call('problem_log').then(paint);

  async function open() {
    say('');
    $('problems-stuck').hidden = true;
    await read().catch(() => {});
    if (!box.open) box.showModal();
    $('problems-scroll').scrollTop = 0;
    $('problems-title').focus();
  }
  /** The file may be in use by another program. Then it would be wrong to act as if it was emptied. */
  async function change(asked, after) {
    const worked = await asked.catch(() => false);
    $('problems-stuck').hidden = worked;
    say(worked ? after : '');
    await read().catch(() => {});
    if (!worked) $('problems-stuck').scrollIntoView({ block: 'nearest' });
  }

  $('problems-copy').addEventListener('click', () => {
    // What is on the screen, not what may have been added since.
    navigator.clipboard.writeText(report).then(() => say(tr('Copied.')), () => say(tr("Couldn't copy it. Select the report above instead.")));
  });
  $('problems-clear').addEventListener('click', async () => {
    await change(call('clear_problems'), tr('Deleted.'));
    if ($('problems-clear').hidden) $('problems-title').focus(); // the button is gone with the list
  });
  $('problems-on').addEventListener('change', (e) => change(call('record_problems', { on: e.target.checked }), ''));
  $('problems-close').addEventListener('click', () => box.close());
  box.addEventListener('click', (e) => { if (e.target === box) box.close(); });

  const notice = $('crashed');
  $('crashed-show').addEventListener('click', () => { notice.hidden = true; open(); });
  const back = () => $('prefs-open').focus({ focusVisible: false }); // both the notice and this page are reached from there
  $('crashed-close').addEventListener('click', () => { notice.hidden = true; back(); });
  box.addEventListener('close', back);
  return {
    open,
    /** Said once after Seikatsu ended without closing. */
    async afterCrash() {
      if (await call('ended_badly').catch(() => false)) notice.hidden = false;
    },
  };
}
