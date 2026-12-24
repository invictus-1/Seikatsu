// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

import { crest, dust, open, still, wear } from './lacquer.js';
import { learn, sentences, tr } from './words.js';

const T = window.__TAURI__ ?? (await import('../dev/mock.js')).default;
const call = T.core.invoke;
const win = T.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

learn(await call('words'));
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

$('bar-name').textContent = removing ? tr('Uninstall Seikatsu') : `Seikatsu ${info.version}`;
$('desktop').checked = info.desktop;
$('desk').hidden = removing || info.mode === 'update';
$('no').hidden = !removing;
// A long path breaks between folders, not inside a name.
if (!removing) $('where').append(...info.dir.split(/(?<=\\)/).flatMap((f) => [f, document.createElement('wbr')]));
if (removing) say(tr('Remove Seikatsu?'), tr('Your apps stay installed, with everything in them.'), tr('Remove||button: Seikatsu'));
else if (info.newer) {
  $('desk').hidden = true;
  say(tr('Yours is newer'), tr('Seikatsu {newer} is installed already. This setup has the older {version}, so there is nothing to do.', info));
} else if (info.existing) say(tr('Update {name}', { name: 'Seikatsu' }), tr('Your apps and preferences stay as they are.'), tr('Update||button'));
else say('Seikatsu', tr('Every app in the suite, installed and kept up to date from one place.'), tr('Install||button'));

async function go() {
  if (busy) return;
  if (step === 'done') return removing ? win.close() : call('setup_launch').catch((e) => say('Seikatsu', String(e), tr('Try again||button')));
  busy = true;
  $('desk').hidden = true;
  $('no').hidden = true;
  say(removing ? tr('Removing Seikatsu') : tr('Installing {name}', { name: 'Seikatsu' }), removing ? tr('One moment.') : tr('This takes a second or two.'));
  try {
    const [left] = await Promise.all([call('setup_run', { desktop: $('desktop').checked }), bloom(!removing)]);
    step = 'done';
    document.body.classList.add('bloomed');
    if (!removing) gold.burst($('crest'));
    if (removing) say(left ? tr('Seikatsu is uninstalled') : tr('Seikatsu is gone'), sentences(tr('Your apps are still here.'), left), tr('Close'));
    else say(tr('Seikatsu is ready'), left || tr('Open it and choose your apps.'), tr('Open Seikatsu'));
  } catch (e) {
    step = 'start';
    $('desk').hidden = removing || info.mode === 'update';
    $('no').hidden = !removing;
    await bloom(removing);
    say(tr("That didn't work"), String(e), tr('Try again||button'));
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
