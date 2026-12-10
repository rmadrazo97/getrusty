import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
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

test('the repo has no banned phrase, no "alternative" framing on the site and no outside images', async () => {
  assert.deepEqual(await checkTree(), []);
});

test('an entry with an alternativeTo field is refused', () => {
  const problems = checkCatalog({ version: 1, apps: [{ ...valid, alternativeTo: 'Bigchat' }] });
  assert.ok(problems.some((p) => p.includes('no alternativeTo field')));
});

test('a name or summary that says "alternative to X" or "X alternative" is refused', () => {
  for (const name of ['Bigchat alternative', 'Alternative to Bigchat', 'An alternative to Bigchat']) {
    const problems = checkCatalog({ version: 1, apps: [{ ...valid, status: 'requested', name }] });
    assert.ok(problems.some((p) => p.includes('the name must not present the app as an alternative')), name);
  }
  for (const summary of ['A light alternative to Bigchat.', 'The Bigchat alternative you wanted.', 'Lighter than other alternatives.']) {
    const problems = checkCatalog({ version: 1, apps: [{ ...valid, status: 'requested', summary }] });
    assert.ok(problems.some((p) => p.includes('the summary must not present the app as an alternative')), summary);
  }
});

test('an original app with its own name passes rule 1', () => {
  const app = { ...valid, status: 'requested', name: 'Chatterbox', summary: 'A light, fast chat app built in Rust.' };
  assert.deepEqual(checkCatalog({ version: 1, apps: [app] }), []);
});

test('the example placeholder entry passes the product rules', () => {
  const example = catalog.apps.find((a) => a.status === 'placeholder');
  assert.ok(example);
  assert.deepEqual(checkCatalog({ version: 1, apps: [example] }), []);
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

test('an entry that is not an object, has bad platforms, no download list or a bad source is refused', () => {
  assert.deepEqual(checkCatalog({ version: 1, apps: [null] }), ['apps[0]: not an object']);
  const platforms = checkCatalog({ version: 1, apps: [{ ...valid, platforms: ['amiga'] }] });
  assert.ok(platforms.some((p) => p.includes('platforms must be a list')));
  const noList = checkCatalog({ version: 1, apps: [{ ...valid, downloads: 'none' }] });
  assert.ok(noList.some((p) => p.includes('downloads must be a list')));
  const source = checkCatalog({ version: 1, apps: [{ ...valid, source: 'https://example.com/x' }] });
  assert.ok(source.some((p) => p.includes('source is null or a https://github.com/ URL')));
});

test('a tree with an outside image, the banned phrase, "<app> in Rust" or an "alternative" page on the site is refused', async () => {
  const root = await mkdtemp(join(tmpdir(), 'rusty-guardrails-'));
  try {
    await mkdir(join(root, 'public/brand'), { recursive: true });
    await writeFile(join(root, 'public/brand/ok.svg'), '<svg xmlns="http://www.w3.org/2000/svg"/>');
    await writeFile(join(root, 'public/logo.png'), '');
    await writeFile(join(root, 'public/index.html'), '<p>Bigchat in Rust</p>');
    await writeFile(join(root, 'public/about.html'), '<p>Light alternatives to heavy apps.</p>');
    await writeFile(join(root, 'notes.md'), ['App', 'Store'].join(''));
    const problems = await checkTree(['Bigchat'], root);
    assert.equal(problems.length, 4, problems.join('\n'));
    assert.ok(problems.some((p) => p.startsWith('public/about.html: presents an app as an alternative')));
    assert.ok(problems.some((p) => p.startsWith('public/logo.png: images belong in public/brand/')));
    assert.ok(problems.some((p) => p.startsWith('public/index.html: says "<app> in Rust"')));
    assert.ok(problems.some((p) => p.startsWith('notes.md: uses a banned phrase')));
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
