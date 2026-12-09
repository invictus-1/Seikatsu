// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

// Runs before anything is drawn, so the first picture already has the right theme.
document.documentElement.dataset.theme = new URLSearchParams(location.search).get('theme') ?? 'royal';
