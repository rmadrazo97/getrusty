import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { BANNED_PHRASE, checkCatalog, checkTree, ROOT } from '../scripts/guardrails.mjs';

const catalog = JSON.parse(await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8'));

const valid = {
  slug: 'example',
  name: 'Example: Chat',
  status: 'placeholder',
  summary: 'Placeholder entry.',
  category: 'Communication',
  platforms: [],
  downloads: [],
  source: null,
  credit: null,
};

test('the catalogue follows the product rules', () => {
  assert.deepEqual(checkCatalog(catalog), []);
});

test('the repo has no banned phrase, no "<app> in Rust" and no outside images', async () => {
  assert.deepEqual(await checkTree(catalog.apps.map((a) => a.name)), []);
});

test('the example placeholder entry passes on its own', () => {
  const example = catalog.apps.find((a) => a.slug === 'example-notes');
  assert.equal(example.status, 'placeholder');
  assert.deepEqual(checkCatalog({ version: 1, apps: [example] }), []);
});

test('an alternativeTo field is refused as an unknown key', () => {
  const problems = checkCatalog({ version: 1, apps: [{ ...valid, alternativeTo: 'Bigchat' }] });
  assert.ok(problems.some((p) => p.includes('unknown field "alternativeTo"')));
});

test('a name that says "in Rust" is refused', () => {
  const problems = checkCatalog({ version: 1, apps: [{ ...valid, name: 'Example chat in Rust' }] });
  assert.ok(problems.some((p) => p.includes('in Rust')));
});

test('a logo field is refused', () => {
  const problems = checkCatalog({ version: 1, apps: [{ ...valid, logo: 'https://example.com/logo.png' }] });
  assert.ok(problems.some((p) => p.includes('unknown field "logo"')));
});

test('a placeholder or requested entry with a download is refused', () => {
  const downloads = [{ platform: 'macos', url: 'https://github.com/o/r/releases/download/v1/a.dmg' }];
  for (const status of ['placeholder', 'requested']) {
    const problems = checkCatalog({ version: 1, apps: [{ ...valid, status, downloads }] });
    assert.ok(problems.some((p) => p.includes('no downloads')), status);
  }
});

test('a name or summary that says "alternative to <app>" or "<app> alternative" is refused', () => {
  for (const text of ['Bigchat alternative', 'Alternative to Bigchat', 'A light alternative to Bigchat.', 'Bigchat Alternatives']) {
    for (const k of ['name', 'summary']) {
      const app = { ...valid, status: 'requested', [k]: text };
      const problems = checkCatalog({ version: 1, apps: [app] });
      assert.ok(problems.some((p) => p.includes(`the ${k} must not say`)), `${k}: ${text}`);
    }
  }
  const own = { ...valid, status: 'requested', name: 'Patina', summary: 'A light, fast clipboard manager.' };
  assert.deepEqual(checkCatalog({ version: 1, apps: [own] }), []);
});

test('a credit names the project, an https URL and the licence', () => {
  const credit = { project: 'Bigchat', url: 'https://github.com/o/bigchat', license: 'MIT' };
  assert.deepEqual(checkCatalog({ version: 1, apps: [{ ...valid, credit }] }), []);
  const bad = checkCatalog({ version: 1, apps: [{ ...valid, credit: { project: 'Bigchat', url: 'http://x' } }] });
  assert.ok(bad.some((p) => p.includes('credit')));
});

test('a download outside GitHub Releases is refused', () => {
  const downloads = [{ platform: 'macos', url: 'https://example.com/a.dmg' }];
  const problems = checkCatalog({ version: 1, apps: [{ ...valid, status: 'beta', downloads }] });
  assert.ok(problems.some((p) => p.includes('GitHub Releases')));
});

test('a placeholder must say it is one', () => {
  const problems = checkCatalog({ version: 1, apps: [{ ...valid, name: 'Chat', summary: 'A chat app.' }] });
  assert.ok(problems.some((p) => p.includes('must say so')));
});

test('the banned phrase is caught in its spellings', () => {
  for (const sep of [' ', '', '-', '_']) {
    for (const s of [`App${sep}Store`, `app${sep}store`, `APP${sep}STORE`]) assert.ok(BANNED_PHRASE.test(s), s);
  }
  assert.ok(!BANNED_PHRASE.test('a store of apps'));
});
