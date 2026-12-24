// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

import { crest, dust, open, still, wear } from './lacquer.js';

const T = window.__TAURI__ ?? (await import('../dev/mock.js')).default;
const call = T.core.invoke;
const win = T.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const info = await call('setup_info');
const removing = info.mode === 'uninstall';
const move = !still();
const gold = dust($('dust'));
wear(info.theme, gold);
gold.set(move);
document.documentElement.classList.toggle('still', !move);

const PETALS = 15;
$('crest').innerHTML = crest(Array(PETALS).fill(removing ? 'have' : ''));
const petals = [...document.querySelectorAll('#crest .petal')];
/** Turns the petals gold, or dark again, one after another. */
async function bloom(have) {
  for (const p of petals) { p.classList.toggle('have', have); if (move) await wait(75); }
}

function say(title, text, go) {
  $('title').textContent = title;
  $('text').textContent = text;
  $('go').hidden = !go;
  $('go').textContent = go ?? '';
}
let step = 'start', busy = false;

$('bar-name').textContent = removing ? 'Uninstall Seikatsu' : `Seikatsu ${info.version}`;
$('desktop').checked = info.desktop;
$('desk').hidden = removing || info.mode === 'update';
$('no').hidden = !removing;
// A long path breaks between folders, not inside a name.
if (!removing) $('where').append(...info.dir.split(/(?<=\\)/).flatMap((f) => [f, document.createElement('wbr')]));
if (removing) say('Remove Seikatsu?', 'Your apps stay installed, with everything in them.', 'Remove');
else if (info.newer) {
  $('desk').hidden = true;
  say('Yours is newer', `Seikatsu ${info.newer} is installed already. This setup has the older ${info.version}, so there is nothing to do.`);
} else if (info.existing) say('Update Seikatsu', 'Your apps and preferences stay as they are.', 'Update');
else say('Seikatsu', 'Every app in the suite, installed and kept up to date from one place.', 'Install');

async function go() {
  if (busy) return;
  if (step === 'done') return removing ? win.close() : call('setup_launch').catch((e) => say('Seikatsu', String(e), 'Try again'));
  busy = true;
  $('desk').hidden = true;
  $('no').hidden = true;
  say(removing ? 'Removing Seikatsu' : 'Installing Seikatsu', removing ? 'One moment.' : 'This takes a second or two.');
  try {
    const [left] = await Promise.all([call('setup_run', { desktop: $('desktop').checked }), bloom(!removing)]);
    step = 'done';
    document.body.classList.add('bloomed');
    if (!removing) gold.burst($('crest'));
    if (removing) say(left ? 'Seikatsu is uninstalled' : 'Seikatsu is gone', left ? `Your apps are still here. ${left}` : 'Your apps are still here.', 'Close');
    else say('Seikatsu is ready', left || 'Open it and choose your apps.', 'Open Seikatsu');
  } catch (e) {
    step = 'start';
    $('desk').hidden = removing || info.mode === 'update';
    $('no').hidden = !removing;
    await bloom(removing);
    say("That didn't work", String(e), 'Try again');
  }
  busy = false;
  $('go').focus({ focusVisible: false });
}

$('go').addEventListener('click', go);
$('no').addEventListener('click', () => win.close());
$('win-close').addEventListener('click', () => { if (!busy) win.close(); });
addEventListener('contextmenu', (e) => e.preventDefault());

if (move && info.mode !== 'update' && !info.newer) open(crest(Array(PETALS).fill('have')), '460ms');
document.documentElement.classList.add('ready');
await document.fonts.ready;
await win.show();
// Started by Seikatsu itself: update, then open the new version.
if (info.mode === 'update' && !info.newer) { await go(); if (step === 'done') { await wait(500); go(); } }
