// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// The list before a big download: how much each app is, what its setup does, and who asks for an administrator.

import { amount, sentences, tr } from './words.js';

const MB = 1048576;
/** From here on the list is shown. */
const BIG = 200 * MB;

/** `apps` as the page has them; `free`: free bytes on the disk, if Windows said so. */
export function plan(apps, free = null) {
  const later = (a) => (a.here ? 0 : a.later);
  const total = apps.reduce((n, a) => n + a.size + later(a), 0);
  const rows = apps.map((a) => ({
    name: a.name,
    size: a.size ? amount(a.size) : tr('size not known'),
    how: sentences(a.hand ? tr('You start its setup yourself.') : a.here ? (a.lost && !a.update ? (a.clicks ? tr('Its setup opens by itself.') : tr('Repairs itself.')) : tr('Updates by itself.')) : tr('Its setup opens by itself.'), later(a) && tr('It then downloads {size} more.', { size: amount(later(a)) })),
    admin: !!a.admin,
  }));
  return {
    ask: total >= BIG || rows.some((r) => r.admin),
    rows,
    sum: !total ? tr('The sizes are not known yet.') : apps.every((a) => a.size) ? tr('Altogether about {size}.', { size: amount(total) }) : tr('Altogether at least {size}.', { size: amount(total) }),
    tight: free !== null && free < total ? tr('Only {size} are free on the disk.', { size: amount(free) }) : '',
  };
}
