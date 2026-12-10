import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { ROOT } from '../scripts/guardrails.mjs';
import { redirectFor, SLUG_REDIRECTS } from '../public/js/redirects.js';

const catalog = JSON.parse(await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8'));

test('the redirect map sends the two old slugs to the new ones', () => {
  assert.deepEqual({ ...SLUG_REDIRECTS }, {
    'maccy-alternative': 'patina',
    'explain-and-send-screenshots-alternative': 'rusty-shot',
  });
  assert.equal(redirectFor('maccy-alternative'), '/app.html?app=patina');
  assert.equal(redirectFor('explain-and-send-screenshots-alternative'), '/app.html?app=rusty-shot');
});

test('every redirect target is in the catalogue and no old slug is', () => {
  const slugs = new Set(catalog.apps.map((a) => a.slug));
  for (const [from, to] of Object.entries(SLUG_REDIRECTS)) {
    assert.ok(slugs.has(to), to);
    assert.ok(!slugs.has(from), from);
  }
});

test('slugs that have not moved are not redirected', () => {
  for (const slug of ['patina', 'rusty-shot', 'example-notes', '', 'toString', '__proto__', undefined]) {
    assert.equal(redirectFor(slug), null, String(slug));
  }
});
