// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

import { crest, dust, now, open, still, wear } from './lacquer.js';
import { plan } from './list.js';
import { problems, watchPage } from './problems.js';
import { MEANS, THEMES } from './themes.js';
import { amount, count, facts, gap, LANGUAGES, learn, megabytes, moment, names, percent, sentences, tr } from './words.js';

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
let tray = 'apps'; // or 'extras', the small tools beside the suite, or 'desktop', in place of Windows' own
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
// Windows lost its entry for these. An update puts it back as well, so a repair is only for the newest version.
const broken = (a) => !!a.lost && !a.update;
const repairs = () => view.apps.filter((a) => broken(a) && jobs.get(a.id)?.phase !== 'yours');
// The last check had every answer and every version could be compared: only then is "up to date" true.
const current = () => !!view.complete && !view.apps.some((a) => a.here && (!a.installed || !a.latest));
const suite = () => view.apps.filter((a) => a.tray === 'apps');
const onTray = () => view.apps.filter((a) => a.tray === tray);
const mb = (n) => (n ? megabytes(n) : '');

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
    case 'queued': return tr('Waiting||on a tile: another one comes first');
    case 'downloading': return percent(j.pct);
    case 'checking': return tr('Checking||on a tile: the download');
    case 'ready': return tr('Next||on a tile: this one is installed next');
    case 'installing': return broken(a) ? tr('Repairing||on a tile') : a.here ? tr('Updating||on a tile') : tr('Installing||on a tile');
    case 'open': return tr('Close it first');
    case 'yours': return tr('Setup ready');
    case 'failed': return tr('Failed');
  }
  if (a.update) return tr('Update||on a tile: there is one');
  if (broken(a)) return tr('Repair||on a tile: it needs one');
  if (a.here) return a.installed ?? tr('Installed||on a tile');
  return picked.has(a.id) ? tr('Selected||on a tile') : mb(a.size);
}

function paintTile(a) {
  const t = document.querySelector(`.tile[data-id="${a.id}"]`);
  if (!t) return;
  const j = jobs.get(a.id);
  t.classList.toggle('have', a.here && !working(a.id));
  t.classList.toggle('update', a.update || broken(a));
  t.classList.toggle('picked', picked.has(a.id));
  if (!a.here && !j) t.setAttribute('aria-pressed', String(picked.has(a.id)));
  else t.removeAttribute('aria-pressed');
  t.classList.toggle('shown', shown === a.id);
  t.classList.toggle('working', working(a.id));
  t.classList.toggle('installing', j?.phase === 'installing');
  t.classList.toggle('failed', j?.phase === 'failed' || j?.phase === 'open');
  t.style.setProperty('--pct', j?.pct ?? 0);
  t.querySelector('.state').textContent = state(a);
  const said = { name: a.name, what: a.english, state: state(a) };
  t.setAttribute('aria-label', a.here ? tr('{name}, {what}. Installed. {state}', said) : tr('{name}, {what}. {state}', said));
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
  const tiles = [...document.querySelectorAll('.tile')], n = tiles.length;
  // Four in a row in a wide window, and already in a usual one if three would push the last apps below its edge.
  const c = innerWidth >= 1500 || (innerWidth >= 1180 && Math.ceil(n / 3) * 142 > $('grid').clientHeight - 20) ? 4 : 3;
  $('grid').style.gridTemplateColumns = '';
  tiles.forEach((t) => { t.style.gridColumn = ''; });
  $('grid').classList.toggle('few', n < c);
  $('grid').classList.toggle('four', c === 4);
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
  const w = Math.floor(wide(rows));
  $('grid').style.setProperty('--wide', `${w}px`);
  // The narrowest ones may be longer, where the rows leave room: a description can take three lines.
  $('grid').style.setProperty('--tall', `${Math.floor(Math.min(w < 112 ? w * 1.75 : w * 1.4634, H / rows - 8))}px`);
  for (let row = 0, i = 0; row < rows; row++) {
    const long = Math.floor(n / rows) + (middle.includes(row) ? 1 : 0);
    for (let k = 0; k < long; k++, i++) tiles[i].style.gridColumn = `${1 + most - long + k * 2} / span 2`;
  }
}
addEventListener('resize', fillRow);

function paintSuite() {
  const run = view.apps.filter((a) => working(a.id));
  const up = updates(), fix = repairs(), here = onTray(), have = here.filter((a) => a.here).length;
  // Drawn again only for a change, so its own movement isn't cut short.
  const kinds = suite().map((a) => (a.update || broken(a) ? 'update' : a.here ? 'have' : '')), key = [now().id, ...kinds].join();
  if ($('crest').dataset.key !== key) $('crest').innerHTML = crest(kinds, now(), suite().map((a) => a.kanji));
  $('crest').dataset.key = key;
  $('crest').classList.toggle('checking', checking);
  const act = $('main-act');
  act.disabled = run.length > 0 || !!own;
  act.hidden = false;
  let head, sub;
  if (run.length) {
    const now = run.find((a) => jobs.get(a.id).phase === 'installing');
    head = !now ? count('Fetching {n} apps', run.length) : broken(now) ? tr('Repairing {name}', now) : now.here ? tr('Updating {name}', now) : tr('Installing {name}', now);
    sub = !now ? tr('Every download is checked before it runs.') : now.here && !(broken(now) && now.clicks) ? jobs.get(now.id).error ?? tr('This takes a moment.') : tr("Follow {name}'s setup. The next one starts when it closes.", now);
    act.textContent = count('{n} to go', run.length);
  } else if (picked.size) {
    const size = view.apps.filter((a) => picked.has(a.id)).reduce((n, a) => n + a.size, 0);
    head = count('{n} apps selected', picked.size);
    const hand = view.apps.filter((a) => a.hand && picked.has(a.id)).map((a) => a.name);
    const pianos = view.apps.find((a) => a.id === 'kanade' && picked.has(a.id));
    sub = sentences(size ? tr('{size} of setups.', { size: mb(size) }) : tr('Size pending.'), pianos && tr('Pianos add about {size}.', { size: amount(pianos.later) }),
      hand.length ? tr('You start {apps} yourself.', { apps: names(hand) }) : tr('Setups open one by one.'));
    act.textContent = hand.length === picked.size ? count('Download {n} setups', hand.length) : hand.length ? count('Get {n} apps', picked.size) : count('Install {n} apps', picked.size);
  } else if (up.length) {
    head = count('{n} updates ready', up.length);
    sub = up.map((a) => a.hand ? tr('{name} (manual setup)', a) : a.name).join(' · ');
    const hand = up.filter((a) => a.hand);
    act.textContent = hand.length === up.length ? tr('Download updates') : up.length === 1 ? tr('Update {name}', up[0]) : tr('Update all');
  } else if (fix.length) {
    head = count('{n} apps to repair', fix.length);
    sub = tr("They are missing from Windows' list of apps: {apps}. The apps and your data are still here.", { apps: names(fix.map((a) => a.name)) });
    act.textContent = fix.every((a) => a.hand) ? count('Download {n} setups', fix.length) : fix.length === 1 ? tr('Repair {name}', fix[0]) : tr('Repair all');
  } else if (yours().length) {
    const list = yours();
    head = count('{n} setups for you', list.length);
    sub = count('Double-click them one by one in the folder: {apps}.', list.length, { apps: facts(...list.map((a) => a.name)) });
    act.textContent = tr('Show the folder');
  } else if (tray === 'extras') {
    head = tr('Extras');
    sub = tr('Small tools beside the suite. More will join them.');
    act.hidden = have === here.length;
    act.textContent = have || here.length > 1 ? tr('Select the rest') : tr('Select {name}', here[0]);
  } else if (tray === 'desktop') {
    head = tr('Your desktop');
    sub = tr('In place of Explorer and the Start menu. Each works on its own.');
    act.hidden = have === here.length;
    act.textContent = have ? tr('Select the rest') : tr('Select both');
  } else if (have === here.length) {
    head = tr('The set is complete');
    sub = !checking && current() ? count('All {n} apps are here and up to date.', have) : count('All {n} apps are installed.', have);
    act.hidden = true;
  } else {
    head = !have ? tr('Choose your apps') : !checking && current() ? tr('Everything is up to date') : tr('Your apps');
    sub = have ? count('{have} of {n} apps are here. Pick more from the tray.', here.length, { have }) : tr('Pick any you like from the tray, or take the whole set.');
    act.textContent = have ? tr('Select the rest') : tr('Select all');
  }
  $('headline').textContent = head;
  $('subline').textContent = sub;
  $('check').textContent = own ? (own.phase === 'downloading' ? tr('Updating Seikatsu, {percent}', { percent: percent(own.pct) }) : own.phase === 'ready' && run.length ? tr('Seikatsu updates next') : tr('Updating {name}', { name: 'Seikatsu' }))
    : checking ? tr('Checking||for updates') : view.hubUpdate ? tr('Update Seikatsu to {version}', { version: view.hubUpdate }) : tr('Check for updates');
  $('check').disabled = checking || !!own;
  $('check').hidden = run.length > 0 && !own;
  for (const b of $('trays').children) {
    const on = b.dataset.tray === tray;
    b.setAttribute('aria-selected', String(on));
    b.tabIndex = on ? 0 : -1;
    b.classList.toggle('news', !on && [...up, ...fix].some((a) => a.tray === b.dataset.tray));
  }
  $('trays').hidden = view.apps.every((a) => a.tray === 'apps');
}
/** Release notes as plain text, without their markdown marks. */
const plain = (md) => md.replace(/\r/g, '').replace(/<[^>]+>/g, '').replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/^#+\s*/gm, '').replace(/^\s*[-*]\s+/gm, '• ').replace(/[*_`]{1,3}([^*_`\n]+)[*_`]{1,3}/g, '$1').replace(/\n{3,}/g, '\n\n').trim();

function lastChecked(seconds) {
  if (!Number.isSafeInteger(seconds) || seconds <= 0) return '';
  const date = new Date(seconds * 1000);
  if (!Number.isFinite(date.getTime())) return '';
  return tr('Last checked {when}', { when: moment(date) });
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
  if (working(a.id)) row.append(...(j.phase === 'installing' ? [] : [btn('quiet', tr('Cancel'), 'cancel')]));
  else if (j?.phase === 'open') row.append(btn('gold', broken(a) ? tr('Close {name} and repair', a) : tr('Close {name} and update', a), 'close'));
  else if (j?.phase === 'yours') row.append(btn('gold', tr('Show the setup'), 'yours'));
  else if (a.hand && (!a.here || a.update)) row.append(btn('gold download', tr('Download setup'), 'get'));
  else if (a.update) row.append(btn('gold', tr('Update to {version}', { version: a.latest }), 'get'));
  else if (broken(a)) row.append(btn('gold', tr('Repair||button'), 'get'));
  else if (!a.here) row.append(btn('gold', tr('Install||button'), 'get'));
  if (a.here) row.append(btn(a.update || broken(a) || j?.phase === 'open' ? 'quiet' : 'gold', tr('Open||button'), 'open'), btn('quiet', tr('Settings'), 'settings'));
  if (a.repo) links.append(btn('', tr('GitHub page'), 'page'));
  if (a.here && a.removable && !working(a.id)) links.append(btn('', tr('Uninstall||button'), 'remove'));
  box.replaceChildren(btn('back', `← ${tr('All apps')}`, 'back'), big, title, make('p', 'about', a.about));
  if (j?.phase === 'failed') box.append(make('p', 'warn', j.error));
  else if (j?.phase === 'open') box.append(make('p', 'warn', broken(a) ? tr("{name} is open, so it wasn't repaired. Anything unsaved will still be asked about.", a) : tr("{name} is open, so it wasn't updated. Anything unsaved will still be asked about.", a)));
  else if (j?.phase === 'yours') box.append(make('p', 'warn', tr('Open the {name} setup yourself. Seikatsu checked it at download. If Windows or antivirus warns you, stop.', a)));
  else if (broken(a) && !working(a.id)) {
    box.append(make('p', 'warn', sentences(tr("{name} is missing from Windows' list of apps. The app and your data are still here. Its setup puts it back.", a), a.hand ? tr('You start its setup yourself.') : a.clicks && tr('Its setup opens by itself.'), a.hand && setupApproval(a.id))));
  }
  else if (a.hand && !working(a.id) && (!a.here || a.update)) {
    box.append(make('p', 'warn', sentences(tr('You open this setup yourself because antivirus software may block automatic installs.'), setupApproval(a.id))));
  }
  else if (!a.here && a.note) box.append(make('p', 'warn', a.note));
  box.append(row);
  const version = a.here ? a.installed : a.latest;
  const about = facts(version && tr('Version {version}', { version }), !a.here && mb(a.size), working(a.id) && state(a)), checked = lastChecked(a.checked);
  if (about || checked) box.append(make('p', 'small', [about, checked].filter(Boolean).join(' · ')));
  if (links.childNodes.length) box.append(links);
  const d = make('details');
  if (a.notes) {
    d.open = !!open;
    d.append(make('summary', '', tr("What's new in {version}", { version: a.latest })), make('p', 'notes', plain(a.notes)));
  }
  box.append(d);
}

function paintFound() {
  const { words, notes = [], error } = found;
  const all = make('button', 'quiet', tr('Show all in Zakki'));
  all.dataset.all = '';
  const list = make('div', 'notes-list');
  list.append(...notes.map((n, i) => {
    const b = make('button', 'note');
    b.dataset.i = i;
    b.append(make('b', '', n.title || tr('Untitled')), make('span', '', n.locked ? tr('Locked||a note') : n.text));
    return b;
  }));
  const head = error ?? (notes.length ? (notes.length < 50 ? count('{n} notes', notes.length) : tr('The first 50 notes')) : tr('No notes found'));
  $('found').replaceChildren(make('h1', '', head), ...(notes.length ? [list, all] : [make('p', 'small', error ? '' : tr('Nothing has “{words}” in it.', { words }))]));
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
  $('grid').setAttribute('aria-label', tray === 'extras' ? tr('Extras') : tray === 'desktop' ? tr('Desktop') : tr('Apps'));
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
  for (const a of view.apps) if (a.here && !a.update && !a.lost && jobs.get(a.id)?.phase === 'yours') jobs.delete(a.id);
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
        toast(current() ? tr('Everything you have is up to date.') : unknown ? tr("Some versions couldn't be compared.") : tr('No new updates found in the last check.'));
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
  if (own) return toast(tr('Seikatsu is updating itself. Do this when it has opened again.'));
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
    if (r.admin) how.append(make('em', '', gap() + tr('It asks for administrator rights.')));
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
    const about = shown === a.id && $('detail').querySelector('.small');
    if (about) about.textContent = facts(a.here && a.installed && tr('Version {version}', { version: a.installed }), state(a));
    return;
  }
  if (j.phase === 'failed') toast(tr('{name}: {text}', { name: a.name, text: j.error }));
  if (j.phase === 'open') toast(broken(a) ? tr('{name} is open. Close it to repair it.', a) : tr('{name} is open. Close it to update.', a));
  await refresh();
  if (j.phase === 'done') {
    const t = document.querySelector(`.tile[data-id="${j.id}"]`);
    t?.classList.add('done-now');
    setTimeout(() => t?.classList.remove('done-now'), 900);
    gold.burst(t);
  }
});

function setupApproval(id) {
  if (id === 'honryuu') return tr('Only its optional firewall rules need an administrator.');
  return view.apps.find((a) => a.id === id)?.admin ? tr('Windows will ask for administrator approval.') : '';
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
    if (add && a.hand) toast(sentences(tr('You open the {name} setup yourself. Antivirus software may block automatic installs.', a), setupApproval(id)));
    else if (add && a.note) toast(tr('{name}: {text}', { name: a.name, text: a.note }));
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
    if (!a.settings) toast(tr('Opening {name}. Its settings are inside.', a));
  }
  if (act === 'remove') {
    // The app's own uninstaller runs; Windows' list opens only when Seikatsu can't vouch for it.
    const ran = await attempt(call('remove', { id }));
    if (ran === false) toast(tr('Find {name} in Windows Settings and check the name before choosing Uninstall.', a));
    else await refresh();
  }
  if (act === 'close') {
    e.target.disabled = true;
    const closed = await attempt(call('close_app', { id }));
    if (closed) get([id]);
    else { toast(tr('{name} is still open. It may be asking you something.', a)); paint(); }
  }
});

$('main-act').addEventListener('click', () => {
  if (picked.size) return get([...picked]);
  if (updates().length) return get(updates().map((a) => a.id));
  if (repairs().length) return get(repairs().map((a) => a.id));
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
  show(null);
}
$('trays').addEventListener('click', (e) => e.target.dataset.tray && pull(e.target.dataset.tray));
$('trays').addEventListener('keydown', (e) => {
  if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
  e.preventDefault();
  const all = [...$('trays').children].map((b) => b.dataset.tray);
  pull(all[(all.indexOf(tray) + (e.key === 'ArrowRight' ? 1 : all.length - 1)) % all.length]);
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
  line.append(ja, make('span', '', a.name), make('em', '', a.id in MEANS ? tr(MEANS[a.id]) : a.english));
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
  for (const old of $('themes').querySelectorAll('.swatch')) old.remove();
  for (const t of THEMES) {
    const l = make('label', 'swatch');
    l.dataset.theme = t.id;
    l.innerHTML = crest(Array(8).fill('have'), t, [], false);
    const ja = make('span', 'name-ja', t.kanji);
    ja.lang = 'ja';
    ja.setAttribute('aria-hidden', 'true');
    l.append(Object.assign(make('input'), { type: 'radio', name: 'theme', value: t.id }), ja, make('span', '', tr(t.name)));
    $('themes').append(l);
  }
}
/** What Preferences shows in words, so that another language can write it again while it is open. */
function writePrefs() {
  buildThemes();
  $('themes').querySelector(`[value="${now().id}"]`).checked = true;
  $('p-lang').replaceChildren(...[['', tr('Same as Windows')], ...LANGUAGES].map(([value, name]) => Object.assign(make('option', '', name), { value, lang: value })));
  $('p-lang').value = view.prefs.language ?? '';
  $('about-hub').textContent = tr('Seikatsu {version}. It only talks to GitHub, to look for updates and download what you choose.', view);
}
$('prefs-open').addEventListener('click', () => {
  writePrefs();
  $('p-check').checked = view.prefs.checkOnOpen;
  $('p-opening').checked = view.prefs.opening;
  $('p-motion').checked = view.prefs.motion;
  $('p-quiet').checked = !!view.prefs.quietArt;
    $('reset-note').hidden = !view.protected;
  // Without this a screen reader reads out every choice in it before the first one.
  $('prefs').setAttribute('aria-describedby', view.protected ? 'reset-why' : 'about-hub');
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
    learn(await call('words'));
    $('grid').replaceChildren();
    $('reset-confirm').close();
    $('prefs').close();
    await refresh();
    dress(view.prefs.theme);
    applyPrefs();
    toast(tr('Preferences reset.'));
  } catch (e) {
    $('reset-error').textContent = String(e);
  } finally {
    $('reset-yes').disabled = false;
  }
});
/** Writes the whole window again in the language that was just chosen. */
async function speak() {
  learn(await call('words'));
  $('grid').replaceChildren();
  await refresh();
  if (found) paintFound();
  writePrefs();
  whisper();
}
$('prefs').addEventListener('change', (e) => {
  const picked = $('themes').querySelector(':checked').value;
  Object.assign(view.prefs, { checkOnOpen: $('p-check').checked, opening: $('p-opening').checked, motion: $('p-motion').checked, quietArt: $('p-quiet').checked, theme: picked, language: $('p-lang').value });
  const { checkOnOpen, opening, motion, quietArt, language } = view.prefs;
  const kept = attempt(call('set_prefs', { checkOnOpen, opening, motion, quietArt, theme: picked, language }));
  if (picked !== now().id) dress(picked, e.target.closest('.swatch'));
  applyPrefs();
  if (e.target === $('p-lang')) kept.then(speak);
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
      return toast(tr('Work is in progress. Close again within five seconds to leave. Open setups may continue.'));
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

learn(await call('words'));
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
if (view.protected) toast(tr("Couldn't read preferences. Changes are temporary until you reset them in Preferences."));
else if (view.prefs.checkOnOpen) check(false);
