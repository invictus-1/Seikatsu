// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// The list before a big download: how much each app is, what its setup does, and who asks for an administrator.

const MB = 1048576;
/** From here on the list is shown. */
const BIG = 200 * MB;
const amount = (n) => (n >= 1000 * MB ? `${(n / 1024 / MB).toFixed(1)} GB` : `${Math.max(1, Math.round(n / MB))} MB`);

/** `apps` as the page has them; `free`: free bytes on the disk, if Windows said so. */
export function plan(apps, free = null) {
  const later = (a) => (a.here ? 0 : a.later);
  const total = apps.reduce((n, a) => n + a.size + later(a), 0);
  const rows = apps.map((a) => ({
    name: a.name,
    size: a.size ? amount(a.size) : 'size not known',
    how: (a.hand ? 'You start its setup yourself.' : a.here ? 'Updates by itself.' : 'Its setup opens by itself.') + (later(a) ? ` It then downloads ${amount(later(a))} more.` : ''),
    admin: !!a.admin,
  }));
  return {
    ask: total >= BIG || rows.some((r) => r.admin),
    rows,
    sum: total ? `Altogether ${apps.every((a) => a.size) ? 'about' : 'at least'} ${amount(total)}.` : 'The sizes are not known yet.',
    tight: free !== null && free < total ? `Only ${amount(free)} are free on the disk.` : '',
  };
}
