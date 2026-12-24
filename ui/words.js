// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// The words, in the chosen language. The English text is the key, and what isn't in the table stays English
// (src-tauri/src/words.rs, src-tauri/lang/). A test there finds every text in these files.

let known = { lang: 'en', table: {}, en: {} }, locale = 'en-GB';

/** The languages of Preferences, each by its own name. */
export const LANGUAGES = [['en', 'English'], ['de', 'Deutsch'], ['es', 'Español'], ['ru', 'Русский'], ['zh', '中文'], ['ja', '日本語'], ['ko', '한국어']];

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (all, k) => (values[k] == null ? all : String(values[k])));
/** Without what comes after ||, which only tells two meanings of one word apart. */
const english = (key) => key.split('||')[0];

/** A text in the chosen language. `values` go where {name} stands. */
export const tr = (key, values = {}) => fill(known.table[key] ?? english(key), values);

/** Which form a number takes: Russian has three, Chinese, Japanese and Korean one. */
const form = (n) => {
  if (known.lang === 'ru') return n % 10 === 1 && n % 100 !== 11 ? 0 : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? 1 : 2;
  return n === 1 ? 0 : 1;
};
/** The same for `n` things. */
export function count(key, n, values = {}) {
  const forms = [].concat(known.table[key] ?? known.en[key] ?? english(key));
  return fill(forms[Math.min(form(n), forms.length - 1)], { n, ...values });
}

const dense = () => known.lang === 'zh' || known.lang === 'ja';
/** What stands between two sentences. */
export const gap = () => (dense() ? '' : ' ');
/** Whole sentences, one after the other. Those left empty don't count. */
export const sentences = (...all) => all.filter(Boolean).join(gap());
/** Facts beside each other: "Version 1.2.0, 12 MB". */
export const facts = (...all) => all.filter(Boolean).join(dense() ? '、' : ', ');
/** "A, B and C" */
export const names = (all) => {
  const list = new Intl.ListFormat(locale, { type: 'conjunction' }).format(all);
  return known.lang === 'zh' ? list.replace('和', ' 和 ') : list; // Between letters and Chinese there is a space.
};

export const percent = (part) => new Intl.NumberFormat(locale, { style: 'percent' }).format(Math.round(part * 100) / 100);
const MB = 1048576;
export const megabytes = (bytes) => tr('{n} MB', { n: Math.max(1, Math.round(bytes / MB)) });
/** 12 MB or 1.5 GB */
export const amount = (bytes) => (bytes < 1000 * MB ? megabytes(bytes)
  : tr('{n} GB', { n: new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(bytes / 1024 / MB) }));
export const day = (date) => date.toLocaleDateString(known.lang === 'en' ? 'en-GB' : locale, { day: 'numeric', month: 'short' });
/** With the time, the way English is written where this person is. */
export const moment = (date) => date.toLocaleString(known.lang === 'en' ? undefined : locale, { dateStyle: 'medium', timeStyle: 'short' });

/** Takes the texts of a language from Rust, and writes those that stand in the page itself. */
export function learn(words) {
  known = words;
  // As it is written where this person is (de-AT), but only simplified Chinese.
  locale = { en: 'en-GB', zh: 'zh-CN' }[known.lang] ?? navigator.languages.find((l) => l.split('-')[0] === known.lang) ?? known.lang;
  document.documentElement.lang = known.lang === 'zh' ? 'zh-Hans' : known.lang;
  for (const [from, to] of [['t', 'textContent'], ['label', 'ariaLabel'], ['title', 'title'], ['hint', 'placeholder']]) {
    for (const e of document.querySelectorAll(`[data-${from}]`)) e[to] = tr(e.dataset[from]);
  }
}
