// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

import { crest, dust, now, open, still, wear } from './lacquer.js';
import { plan } from './list.js';
import { problems, watchPage } from './problems.js';
import { MEANS, THEMES } from './themes.js';

// In a plain browser (npm-free design work and the README's pictures) dev/mock.js stands in for Rust.
const T = window.__TAURI__ ?? (await import('../dev/mock.js')).default;
const call = T.core.invoke;
watchPage(call);
const trouble = problems(call);
const win = T.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);
const make = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls ?? '', textContent: text ?? '' });

let view = { apps: [], prefs: {} };
let shown = null; // the app whose page is open
let tray = 'apps'; // or 'extras', the small tools beside the suite
let checking = false;
let found = null; // {words, notes} or {words, error} while Zakki's notes are searched
let own = null; // Seikatsu's own update, {phase, pct}
const picked = new Set(); // to install
const jobs = new Map(); // id → {phase, pct, error}
const gold = dust($('dust'));

const WORKING = ['queued', 'downloading', 'checking', 'ready', 'installing'];
const working = (id) => WORKING.includes(jobs.get(id)?.phase);
const yours = () => view.apps.filter((a) => jobs.get(a.id)?.phase === 'yours'); // setups the person starts
const updates = () => view.apps.filter((a) => a.update && jobs.get(a.id)?.phase !== 'yours');
// The last check had every answer and every version could be compared: only then is "up to date" true.
const current = () => !!view.complete && !view.apps.some((a) => a.here && (!a.installed || !a.latest));
const suite = () => view.apps.filter((a) => !a.extra);
const onTray = () => view.apps.filter((a) => !!a.extra === (tray === 'extras'));
const mb = (n) => (n ? `${Math.max(1, Math.round(n / 1048576))} MB` : '');
const plural = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;

function toast(text) {
  $('toast').textContent = text;
  $('toast').classList.add('on');
  clearTimeout(toast.t);
  toast.t = setTimeout(() => $('toast').classList.remove('on'), Math.max(5200, text.length * 55)); // time to read it
}
const attempt = (p) => Promise.resolve(p).catch((e) => toast(String(e)));

/** What a tile says on its right. */
function state(a) {
  const j = jobs.get(a.id);
  switch (j?.phase) {
    case 'queued': return 'Waiting';
    case 'downloading': return `${Math.round(j.pct * 100)}%`;
    case 'checking': return 'Checking';
    case 'ready': return 'Next';
    case 'installing': return a.here ? 'Updating' : 'Installing';
    case 'open': return 'Close it first';
    case 'yours': return 'Setup ready';
    case 'failed': return 'Failed';
  }
  if (a.update) return 'Update';
  if (a.here) return a.installed ?? 'Installed';
  return picked.has(a.id) ? 'Selected' : mb(a.size);
}

function paintTile(a) {
  const t = document.querySelector(`.tile[data-id="${a.id}"]`);
  if (!t) return;
  const j = jobs.get(a.id);
  t.classList.toggle('have', a.here && !working(a.id));
  t.classList.toggle('update', a.update);
  t.classList.toggle('picked', picked.has(a.id));
  if (!a.here && !j) t.setAttribute('aria-pressed', String(picked.has(a.id)));
  else t.removeAttribute('aria-pressed');
  t.classList.toggle('shown', shown === a.id);
  t.classList.toggle('working', working(a.id));
  t.classList.toggle('installing', j?.phase === 'installing');
  t.classList.toggle('failed', j?.phase === 'failed' || j?.phase === 'open');
  t.style.setProperty('--pct', j?.pct ?? 0);
  t.querySelector('.state').textContent = state(a);
  t.setAttribute('aria-label', `${a.name}, ${a.english}. ${a.here ? `Installed. ${state(a)}` : state(a)}`);
}

function buildGrid() {
  const have = [...document.querySelectorAll('.tile')].map((t) => t.dataset.id).join();
  if (have === onTray().map((a) => a.id).join()) return;
  $('grid').replaceChildren(...onTray().map((a, i) => {
    const t = make('button', 'tile');
    t.dataset.id = a.id;
    t.style.setProperty('--i', i);
    const icon = Object.assign(make('img', 'icon'), { src: `icons/${a.id}.png`, alt: '', draggable: false });
    const who = make('span', 'who');
    who.append(make('span', 'name', a.name), make('span', 'english', a.english), make('span', 'state'));
    const kanji = make('span', 'kanji', a.kanji);
    kanji.lang = 'ja';
    t.style.setProperty('--brush', `url(royal/${a.id}.svg)`);
    t.append(make('i', 'ring'), kanji, icon, who, make('i', 'play'));
    return t;
  }));
  fillRow();
}

/** Whatever the number of apps, the tray has no holes: the first tile takes two places, then the last ones. */
function fillRow() {
  const tiles = [...document.querySelectorAll('.tile')], n = tiles.length, c = innerWidth >= 1500 ? 4 : 3;
  $('grid').style.gridTemplateColumns = '';
  tiles.forEach((t) => { t.style.gridColumn = ''; });
  $('grid').classList.toggle('few', n < c);
  if (now().hang && n) return hangRows(tiles);
  const holes = n < c ? 0 : (c - (n % c)) % c;
  tiles.forEach((t, i) => t.classList.toggle('wide', [0, n - 1, n - 2].slice(0, holes).includes(i)));
}
/** Scrolls keep their shape, so they go in as many rows as make them largest, with the longer rows in the middle. */
function hangRows(tiles) {
  // One or two alone would be as tall as the window, so they get the size of three.
  const n = tiles.length, room = Math.max(n, 3), W = $('grid').clientWidth - 30, H = $('grid').clientHeight - 18;
  const wide = (rows) => Math.min(W / Math.ceil(room / rows) - 8, (H / rows - 8) / 1.4634);
  const rows = [1, 2, 3, 4, 5].reduce((a, b) => (wide(b) > wide(a) ? b : a)), most = Math.ceil(room / rows);
  const middle = [...Array(rows).keys()].sort((a, b) => Math.abs(a - (rows - 1) / 2) - Math.abs(b - (rows - 1) / 2)).slice(0, n % rows);
  $('grid').style.gridTemplateColumns = `repeat(${most * 2}, minmax(0, 1fr))`;
  $('grid').style.setProperty('--wide', `${Math.floor(wide(rows))}px`);
  for (let row = 0, i = 0; row < rows; row++) {
    const long = Math.floor(n / rows) + (middle.includes(row) ? 1 : 0);
    for (let k = 0; k < long; k++, i++) tiles[i].style.gridColumn = `${1 + most - long + k * 2} / span 2`;
  }
}
addEventListener('resize', fillRow);

function paintSuite() {
  const run = view.apps.filter((a) => working(a.id));
  const up = updates(), here = onTray(), have = here.filter((a) => a.here).length, extras = tray === 'extras';
  // Drawn again only for a change, so its own movement isn't cut short.
  const kinds = suite().map((a) => (a.update ? 'update' : a.here ? 'have' : '')), key = [now().id, ...kinds].join();
  if ($('crest').dataset.key !== key) $('crest').innerHTML = crest(kinds, now(), suite().map((a) => a.kanji));
  $('crest').dataset.key = key;
  $('crest').classList.toggle('checking', checking);
  const act = $('main-act');
  act.disabled = run.length > 0 || !!own;
  act.hidden = false;
  let head, sub;
  if (run.length) {
    const now = run.find((a) => jobs.get(a.id).phase === 'installing');
    head = now ? `${now.here ? 'Updating' : 'Installing'} ${now.name}` : `Fetching ${plural(run.length, 'app')}`;
    sub = now ? (now.here ? jobs.get(now.id).error ?? 'This takes a moment.' : `Follow ${now.name}'s setup. The next one starts when it closes.`) : 'Every download is checked before it runs.';
    act.textContent = `${run.length} to go`;
  } else if (picked.size) {
    const size = view.apps.filter((a) => picked.has(a.id)).reduce((n, a) => n + a.size, 0);
    head = `${plural(picked.size, 'app')} selected`;
    const hand = view.apps.filter((a) => a.hand && picked.has(a.id)).map((a) => a.name);
    sub = size ? `${mb(size)} of setups.` : 'Size pending.';
    if (picked.has('kanade')) sub += ' Pianos add about 1.5 GB.';
    sub += hand.length ? ` You start ${hand.join(', ').replace(/, ([^,]*)$/, ' and $1')} yourself.` : ' Setups open one by one.';
    act.textContent = hand.length === picked.size ? `Download ${plural(hand.length, 'setup')}` : `${hand.length ? 'Get' : 'Install'} ${plural(picked.size, 'app')}`;
  } else if (up.length) {
    head = `${plural(up.length, 'update')} ready`;
    sub = up.map((a) => a.hand ? `${a.name} (manual setup)` : a.name).join(' · ');
    const hand = up.filter((a) => a.hand);
    act.textContent = hand.length === up.length ? 'Download updates' : up.length === 1 ? `Update ${up[0].name}` : 'Update all';
  } else if (yours().length) {
    const list = yours();
    head = `${plural(list.length, 'setup')} for you`;
    sub = `Double-click ${list.length === 1 ? 'it' : 'them one by one'} in the folder: ${list.map((a) => a.name).join(', ')}.`;
    act.textContent = 'Show the folder';
  } else if (extras) {
    head = 'Extras';
    sub = 'Small tools beside the suite. More will join them.';
    act.hidden = have === here.length;
    act.textContent = have || here.length > 1 ? 'Select the rest' : `Select ${here[0]?.name}`;
  } else if (have === here.length) {
    head = 'The set is complete';
    sub = !checking && current() ? `All ${have} apps are here and up to date.` : `All ${have} apps are installed.`;
    act.hidden = true;
  } else {
    head = !have ? 'Choose your apps' : !checking && current() ? 'Everything is up to date' : 'Your apps';
    sub = have ? `${have} of ${here.length} apps are here. Pick more from the tray.` : 'Pick any you like from the tray, or take the whole set.';
    act.textContent = have ? 'Select the rest' : 'Select all';
  }
  $('headline').textContent = head;
  $('subline').textContent = sub;
  $('check').textContent = own ? (own.phase === 'downloading' ? `Updating Seikatsu, ${Math.round(own.pct * 100)}%` : own.phase === 'ready' && run.length ? 'Seikatsu updates next' : 'Updating Seikatsu') : checking ? 'Checking' : view.hubUpdate ? `Update Seikatsu to ${view.hubUpdate}` : 'Check for updates';
  $('check').disabled = checking || !!own;
  $('check').hidden = run.length > 0 && !own;
  for (const b of $('trays').children) {
    const on = b.dataset.tray === tray;
    b.setAttribute('aria-selected', String(on));
    b.tabIndex = on ? 0 : -1;
    b.classList.toggle('news', !on && up.some((a) => !!a.extra === (b.dataset.tray === 'extras')));
  }
  $('trays').hidden = !view.apps.some((a) => a.extra);
}
/** Release notes as plain text, without their markdown marks. */
const plain = (md) => md.replace(/\r/g, '').replace(/<[^>]+>/g, '').replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/^#+\s*/gm, '').replace(/^\s*[-*]\s+/gm, '• ').replace(/[*_`]{1,3}([^*_`\n]+)[*_`]{1,3}/g, '$1').replace(/\n{3,}/g, '\n\n').trim();

function lastChecked(seconds) {
  if (!Number.isSafeInteger(seconds) || seconds <= 0) return '';
  const date = new Date(seconds * 1000);
  if (!Number.isFinite(date.getTime())) return '';
  return 'Last checked ' + date.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

function paintDetail() {
  const a = view.apps.find((x) => x.id === shown), box = $('detail');
  $('suite').hidden = !!a || !!found;
  box.hidden = !a;
  $('found').hidden = !!a || !found;
  $('seek').hidden = !view.apps.some((x) => x.searches);
  if (!a) return void delete box.dataset.id;
  const j = jobs.get(a.id), open = box.querySelector('details')?.open;
  const btn = (cls, text, act) => { const b = make('button', cls, text); b.dataset.act = act; return b; };
  const title = make('div');
  title.append(make('h1', '', a.name), make('p', 'english', a.english));
  const big = make('div', `big leaf${box.dataset.id === a.id ? '' : ' fresh'}`, a.kanji);
  box.dataset.id = a.id;
  big.lang = 'ja';
  big.style.setProperty('--brush', `url(royal/${a.id}.svg)`);
  const row = make('div', 'row'), links = make('div', 'links');
  if (working(a.id)) row.append(...(j.phase === 'installing' ? [] : [btn('quiet', 'Cancel', 'cancel')]));
  else if (j?.phase === 'open') row.append(btn('gold', `Close ${a.name} and update`, 'close'));
  else if (j?.phase === 'yours') row.append(btn('gold', 'Show the setup', 'yours'));
  else if (a.hand && (!a.here || a.update)) row.append(btn('gold download', 'Download setup', 'get'));
  else if (a.update) row.append(btn('gold', `Update to ${a.latest}`, 'get'));
  else if (!a.here) row.append(btn('gold', 'Install', 'get'));
  if (a.here) row.append(btn(a.update || j?.phase === 'open' ? 'quiet' : 'gold', 'Open', 'open'), btn('quiet', 'Settings', 'settings'));
  if (a.repo) links.append(btn('', 'GitHub page', 'page'));
  if (a.here && a.removable && !working(a.id)) links.append(btn('', 'Uninstall', 'remove'));
  box.replaceChildren(btn('back', '← All apps', 'back'), big, title, make('p', 'about', a.about));
  if (j?.phase === 'failed') box.append(make('p', 'warn', j.error));
  else if (j?.phase === 'open') box.append(make('p', 'warn', `${a.name} is open, so it wasn't updated. Anything unsaved will still be asked about.`));
  else if (j?.phase === 'yours') box.append(make('p', 'warn', `Open the ${a.name} setup yourself. Seikatsu checked it at download. If Windows or antivirus warns you, stop.`));
  else if (a.hand && !working(a.id) && (!a.here || a.update)) {
    const admin = setupApproval(a.id);
    box.append(make('p', 'warn', `You open this setup yourself because antivirus software may block automatic installs.${admin}`));
  }
  else if (!a.here && a.note) box.append(make('p', 'warn', a.note));
  box.append(row);
  const facts = [a.here && a.installed && `Version ${a.installed}`, !a.here && a.latest && `Version ${a.latest}`, !a.here && mb(a.size), working(a.id) && state(a)].filter(Boolean);
  const checked = lastChecked(a.checked);
  if (facts.length || checked) box.append(make('p', 'small', [facts.join(', '), checked].filter(Boolean).join(' · ')));
  if (links.childNodes.length) box.append(links);
  const d = make('details');
  if (a.notes) {
    d.open = !!open;
    d.append(make('summary', '', `What's new in ${a.latest}`), make('p', 'notes', plain(a.notes)));
  }
  box.append(d);
}

function paintFound() {
  const { words, notes = [], error } = found;
  const all = make('button', 'quiet', 'Show all in Zakki');
  all.dataset.all = '';
  const list = make('div', 'notes-list');
  list.append(...notes.map((n, i) => {
    const b = make('button', 'note');
    b.dataset.i = i;
    b.append(make('b', '', n.title || 'Untitled'), make('span', '', n.locked ? 'Locked' : n.text));
    return b;
  }));
  const head = error ?? (notes.length ? (notes.length < 50 ? plural(notes.length, 'note') : 'The first 50 notes') : 'No notes found');
  $('found').replaceChildren(make('h1', '', head), ...(notes.length ? [list, all] : [make('p', 'small', error ? '' : `Nothing has “${words}” in it.`)]));
}

let turn = 0;
/** Zakki is asked after a short pause in typing. Only the newest question's answer counts. */
function seek() {
  const words = $('seek').value.trim(), mine = ++turn;
  clearTimeout(seek.t);
  if (!words) {
    found = null;
    $('found').replaceChildren();
    return paintDetail();
  }
  seek.t = setTimeout(async () => {
    const answer = await call('find_notes', { words }).then((notes) => ({ words, notes }), (e) => ({ words, error: String(e) }));
    if (mine !== turn) return;
    found = answer;
    shown = null;
    paintFound();
    paint();
  }, 150);
}
const forget = () => { $('seek').value = ''; seek(); };
const openNote = (n) => attempt(call('open_note', { path: n?.path ?? null, line: n?.line ?? 0, locked: !!n?.locked, words: found.words }));
$('seek').addEventListener('input', seek);
$('found').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (b) openNote(b.dataset.i ? found.notes[b.dataset.i] : null);
});
$('side').addEventListener('keydown', (e) => {
  const list = [...$('found').querySelectorAll('.note')], at = list.indexOf(document.activeElement);
  if (!found || $('found').hidden) return;
  if (e.key === 'Enter' && e.target === $('seek') && !e.isComposing && list.length && found.words === $('seek').value.trim()) openNote(found.notes[0]);
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp' || e.isComposing) return;
  e.preventDefault();
  if (e.key === 'ArrowUp' && at <= 0) $('seek').focus();
  else list[at + (e.key === 'ArrowDown' ? 1 : -1)]?.focus();
});

function paint() {
  buildGrid();
  view.apps.forEach(paintTile);
  paintSuite();
  paintDetail();
}

let asked = 0;
/** Several can be under way at once. An answer that was overtaken by a newer one is dropped. */
async function refresh() {
  const mine = ++asked, answer = await call('view');
  if (mine !== asked) return;
  view = answer;
  if (!view.apps.some((a) => a.searches) && ($('seek').value || found)) forget();
  for (const id of picked) if (view.apps.find((a) => a.id === id)?.here) picked.delete(id);
  for (const a of view.apps) if (a.here && !a.update && jobs.get(a.id)?.phase === 'yours') jobs.delete(a.id);
  paint();
}

async function check(force) {
  if (checking) return;
  checking = true;
  paintSuite();
  const before = performance.now();
  try {
    await call('check', { force });
    if (force) {
      await new Promise((r) => setTimeout(r, Math.max(0, 600 - (performance.now() - before))));
      view = await call('view');
      if (!updates().length && !view.hubUpdate) {
        const unknown = view.apps.some((a) => a.here && (!a.installed || !a.latest));
        toast(current() ? 'Everything you have is up to date.' : unknown ? "Some versions couldn't be compared." : 'No new updates found in the last check.');
      }
    }
  } catch (e) {
    toast(String(e));
  }
  checking = false;
  await refresh();
}

/** Starts the downloads. `sure`: the list before a big one was shown and answered. */
function get(ids, sure = false) {
  // Seikatsu closes for its own update, so nothing new is begun before that.
  if (own) return toast('Seikatsu is updating itself. Do this when it has opened again.');
  const before = plan(ids.map((id) => view.apps.find((a) => a.id === id)).filter(Boolean), view.free);
  if (before.ask && !sure) return showList(ids, before);
  for (const id of ids) { jobs.set(id, { phase: 'queued', pct: 0 }); picked.delete(id); }
  paint();
  attempt(call('start', { ids }));
}

/** Shown before a big download, or one that needs an administrator. "Not now" and Escape change nothing. */
function showList(ids, { rows, sum, tight }) {
  $('list-apps').replaceChildren(...rows.map((r) => {
    const li = make('li'), how = make('span', '', r.how);
    if (r.admin) how.append(make('em', '', ' It asks for administrator rights.'));
    li.append(make('b', '', r.name), make('i', '', r.size), how);
    return li;
  }));
  $('list-sum').textContent = sum;
  $('list-tight').textContent = tight;
  $('list-tight').hidden = !tight;
  $('list-yes').onclick = () => { $('list').close(); get(ids, true); };
  $('list').showModal();
  $('list-apps').scrollTop = 0;
}
$('list-no').addEventListener('click', () => $('list').close());
$('list').addEventListener('click', (e) => { if (e.target === $('list')) $('list').close(); });

T.event.listen('job', async ({ payload: j }) => {
  if (j.phase === 'queued') warned = null;
  const was = jobs.get(j.id)?.phase;
  const a = view.apps.find((x) => x.id === j.id);
  if (j.id === 'seikatsu') {
    own = WORKING.includes(j.phase) ? j : null;
    if (j.error) toast(j.error);
    return paintSuite();
  }
  if (!a) return;
  if (['done', 'skipped', 'cancelled'].includes(j.phase)) jobs.delete(j.id);
  else jobs.set(j.id, j);
  if (j.phase === was && !j.error) { // only the gold has moved
    paintTile(a);
    const facts = shown === a.id && $('detail').querySelector('.small');
    if (facts) facts.textContent = [a.here && a.installed && `Version ${a.installed}`, state(a)].filter(Boolean).join(', ');
    return;
  }
  if (j.phase === 'failed') toast(`${a.name}: ${j.error}`);
  if (j.phase === 'open') toast(`${a.name} is open. Close it to update.`);
  await refresh();
  if (j.phase === 'done') {
    const t = document.querySelector(`.tile[data-id="${j.id}"]`);
    t?.classList.add('done-now');
    setTimeout(() => t?.classList.remove('done-now'), 900);
    gold.burst(t);
  }
});

function setupApproval(id) {
  if (id === 'honryuu') return ' Only its optional firewall rules need an administrator.';
  return view.apps.find((a) => a.id === id)?.admin ? ' Windows will ask for administrator approval.' : '';
}

function show(id) {
  if ($('seek').value) forget();
  shown = id;
  paint();
  if (id) { $('detail').style.animation = 'none'; void $('detail').offsetWidth; $('detail').style.animation = ''; }
}

$('grid').addEventListener('click', (e) => {
  const id = e.target.closest('.tile')?.dataset.id;
  const a = view.apps.find((x) => x.id === id);
  if (!a) return show(null);
  // Something to install is picked with a click. Anything else opens its page.
  if (!a.here && !jobs.has(id)) {
    const add = !picked.has(id);
    if (add) picked.add(id); else picked.delete(id);
    if (add && a.hand) toast(`You open the ${a.name} setup yourself. Antivirus software may block automatic installs.` + setupApproval(id));
    else if (add && a.note) toast(`${a.name}: ${a.note}`);
    if (add) gold.burst(e.target.closest('.tile').querySelector('.kanji'));
    return show(null);
  }
  show(shown === id ? null : id);
});
$('grid').addEventListener('contextmenu', (e) => {
  const id = e.target.closest('.tile')?.dataset.id;
  if (id) show(id);
});
$('grid').addEventListener('dblclick', (e) => {
  const a = view.apps.find((x) => x.id === e.target.closest('.tile')?.dataset.id);
  if (a?.here && !working(a.id)) attempt(call('open', { id: a.id, settings: false }));
});
$('grid').addEventListener('pointermove', (e) => {
  const t = e.target.closest('.tile');
  if (!t || document.documentElement.classList.contains('still')) return;
  const r = t.getBoundingClientRect(), x = (e.clientX - r.x) / r.width, y = (e.clientY - r.y) / r.height;
  for (const [k, v] of [['--mx', `${x * 100}%`], ['--my', `${y * 100}%`], ['--rx', `${(.5 - y) * 7}deg`], ['--ry', `${(x - .5) * 7}deg`]]) t.style.setProperty(k, v);
});
for (const [type, on] of [['pointerover', true], ['pointerout', false]]) {
  $('grid').addEventListener(type, (e) => {
    const t = e.target.closest('.tile');
    if (!t) return;
    if (!on && !t.contains(e.relatedTarget)) { t.style.setProperty('--rx', '0deg'); t.style.setProperty('--ry', '0deg'); }
    const i = suite().findIndex((a) => a.id === t.dataset.id);
    $('crest').querySelector(`[data-i="${i}"]`)?.classList.toggle('lit', on);
  });
}

$('detail').addEventListener('click', async (e) => {
  const act = e.target.closest('[data-act]')?.dataset.act, id = shown;
  const a = view.apps.find((x) => x.id === id);
  if (act === 'back') show(null);
  if (act === 'get') get([id]);
  if (act === 'cancel') attempt(call('cancel', { id }));
  if (act === 'yours') attempt(call('show_setups'));
  if (act === 'page') attempt(call('page', { id }));
  if (act === 'open') attempt(call('open', { id, settings: false }));
  if (act === 'settings') {
    attempt(call('open', { id, settings: true }));
    if (!a.settings) toast(`Opening ${a.name}. Its settings are inside.`);
  }
  if (act === 'remove') {
    // The app's own uninstaller runs; Windows' list opens only when Seikatsu can't vouch for it.
    const ran = await attempt(call('remove', { id }));
    if (ran === false) toast(`Find ${a.name} in Windows Settings and check the name before choosing Uninstall.`);
    else await refresh();
  }
  if (act === 'close') {
    e.target.disabled = true;
    const closed = await attempt(call('close_app', { id }));
    if (closed) get([id]);
    else { toast(`${a.name} is still open. It may be asking you something.`); paint(); }
  }
});

$('main-act').addEventListener('click', () => {
  if (picked.size) return get([...picked]);
  if (updates().length) return get(updates().map((a) => a.id));
  if (yours().length) return attempt(call('show_setups'));
  for (const a of onTray()) if (!a.here) picked.add(a.id);
  paint();
});
$('check').addEventListener('click', () => {
  if (!view.hubUpdate) return check(true);
  own = { phase: 'queued', pct: 0 };
  paintSuite();
  attempt(call('start', { ids: ['seikatsu'] }));
});
$('crest').addEventListener('click', () => check(true));

function pull(name) {
  if (tray === name) return;
  tray = name;
  $('grid').setAttribute('aria-label', name === 'extras' ? 'Extras' : 'Apps');
  show(null);
}
$('trays').addEventListener('click', (e) => e.target.dataset.tray && pull(e.target.dataset.tray));
$('trays').addEventListener('keydown', (e) => {
  if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
  e.preventDefault();
  pull(tray === 'apps' ? 'extras' : 'apps');
  $('trays').querySelector('[aria-selected="true"]').focus();
});

/** The apps take turns under the crest, each with what its name means. */
let voice = 0;
function whisper() {
  const a = view.apps[voice++ % view.apps.length], w = $('whisper');
  if (!a || document.documentElement.classList.contains('asleep') || !w.offsetParent) return;
  const ja = make('b', '', a.kanji);
  ja.lang = 'ja';
  const line = make('span');
  line.append(ja, make('span', '', a.name), make('em', '', MEANS[a.id] ?? a.english));
  w.replaceChildren(line);
}
setInterval(whisper, 3200);

function applyPrefs() {
  const move = view.prefs.motion && !still();
  document.documentElement.classList.toggle('still', !move);
  document.documentElement.classList.toggle('quiet-art', !!view.prefs.quietArt);
  gold.set(move);
}
/** The new theme spreads from where it was picked. */
function dress(id, from) {
  const put = () => { wear(id, gold); fillRow(); paintSuite(); };
  if (!from || !document.startViewTransition || document.documentElement.classList.contains('still')) return put();
  const r = from.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
  document.startViewTransition(put).ready.then(() => document.documentElement.animate(
    { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))}px at ${x}px ${y}px)`] },
    { duration: 480, easing: 'cubic-bezier(.4, 0, .2, 1)', pseudoElement: '::view-transition-new(root)' })).catch(() => {});
}
function buildThemes() {
  if ($('themes').querySelector('.swatch')) return;
  for (const t of THEMES) {
    const l = make('label', 'swatch');
    l.dataset.theme = t.id;
    l.innerHTML = crest(Array(8).fill('have'), t, [], false);
    const ja = make('span', 'name-ja', t.kanji);
    ja.lang = 'ja';
    ja.setAttribute('aria-hidden', 'true');
    l.append(Object.assign(make('input'), { type: 'radio', name: 'theme', value: t.id }), ja, make('span', '', t.name));
    $('themes').append(l);
  }
}
$('prefs-open').addEventListener('click', () => {
  buildThemes();
  $('themes').querySelector(`[value="${now().id}"]`).checked = true;
  $('p-check').checked = view.prefs.checkOnOpen;
  $('p-opening').checked = view.prefs.opening;
  $('p-motion').checked = view.prefs.motion;
  $('p-quiet').checked = !!view.prefs.quietArt;
  $('about-hub').textContent = `Seikatsu ${view.version}. It only talks to GitHub, to look for updates and download what you choose.`;
  $('reset-note').hidden = !view.protected;
  $('prefs').showModal();
});
$('reset-ask').addEventListener('click', () => {
  $('reset-error').textContent = '';
  $('reset-confirm').showModal();
});
$('reset-cancel').addEventListener('click', () => $('reset-confirm').close());
$('reset-yes').addEventListener('click', async () => {
  $('reset-yes').disabled = true;
  try {
    await call('reset_prefs');
    $('reset-confirm').close();
    $('prefs').close();
    await refresh();
    dress(view.prefs.theme);
    applyPrefs();
    toast('Preferences reset.');
  } catch (e) {
    $('reset-error').textContent = String(e);
  } finally {
    $('reset-yes').disabled = false;
  }
});
$('prefs').addEventListener('change', (e) => {
  const picked = $('themes').querySelector(':checked').value;
  Object.assign(view.prefs, { checkOnOpen: $('p-check').checked, opening: $('p-opening').checked, motion: $('p-motion').checked, quietArt: $('p-quiet').checked, theme: picked });
  const { checkOnOpen, opening, motion, quietArt } = view.prefs;
  attempt(call('set_prefs', { checkOnOpen, opening, motion, quietArt, theme: picked }));
  if (picked !== now().id) dress(picked, e.target.closest('.swatch'));
  applyPrefs();
});
$('prefs').addEventListener('click', (e) => { if (e.target === $('prefs')) $('prefs').close(); });
$('prefs-close').addEventListener('click', () => $('prefs').close());
$('problems-open').addEventListener('click', () => { $('prefs').close(); trouble.open(); });
$('hub-page').addEventListener('click', () => call('page', { id: 'seikatsu' }));

$('win-min').addEventListener('click', () => win.minimize());
$('win-max').addEventListener('click', () => win.toggleMaximize());
let warned = null;
$('win-close').addEventListener('click', async () => {
  if (await call('busy')) {
    const now = performance.now();
    if (warned === null || now - warned > 5200) {
      warned = now;
      return toast('Work is in progress. Close again within five seconds to leave. Open setups may continue.');
    }
    if (now - warned < 450) return;
  }
  win.close();
});

addEventListener('keydown', (e) => {
  const asking = $('prefs').open || $('problems').open || $('list').open;
  if (e.key === 'Escape' && !asking && !e.isComposing) {
    if ($('seek').value) { e.preventDefault(); forget(); $('seek').focus(); } else if (shown) show(null);
  }
  if (e.key.toLowerCase() === 'f' && e.ctrlKey && !asking) { e.preventDefault(); if (!$('seek').hidden) { $('seek').focus(); $('seek').select(); } }
  if (e.key === 'F5') { e.preventDefault(); check(true); }
  const at = document.activeElement?.closest?.('.tile');
  const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -1, ArrowDown: 1 }[e.key];
  if (at && step) {
    e.preventDefault();
    const all = [...document.querySelectorAll('.tile')];
    (e.key === 'ArrowUp' || e.key === 'ArrowDown' ? nextRow(all, at, step) : all[all.indexOf(at) + step])?.focus();
  }
});
/** The tile in the next row up or down that is nearest. */
function nextRow(all, at, step) {
  const mid = (t) => t.offsetLeft + t.offsetWidth / 2, tops = all.map((t) => t.offsetTop).filter((y) => (y - at.offsetTop) * step > 4);
  const top = step > 0 ? Math.min(...tops) : Math.max(...tops);
  return all.filter((t) => Math.abs(t.offsetTop - top) < 5).sort((a, b) => Math.abs(mid(a) - mid(at)) - Math.abs(mid(b) - mid(at)))[0];
}
addEventListener('contextmenu', (e) => e.preventDefault());
// An app may have been installed, removed or updated elsewhere meanwhile.
addEventListener('focus', () => { if (view.apps.length && ![...jobs.keys()].some(working)) refresh(); });

view = await call('view');
wear(view.prefs.theme, gold);
applyPrefs();
if (view.prefs.opening && view.prefs.motion && !still()) {
  const done = open(crest(suite().map(() => 'have'), now(), suite().map((a) => a.kanji)), '420ms');
  setTimeout(() => document.documentElement.style.removeProperty('--wait'), 2500);
  for (const e of ['pointerdown', 'keydown']) addEventListener(e, done, { once: true });
}
document.documentElement.classList.add('first');
setTimeout(() => document.documentElement.classList.remove('first'), 5000);
paint();
whisper();
document.documentElement.classList.add('ready');
await document.fonts.ready;
await call('reveal');
trouble.afterCrash();
if (view.protected) toast("Couldn't read preferences. Changes are temporary until you reset them in Preferences.");
else if (view.prefs.checkOnOpen) check(false);
