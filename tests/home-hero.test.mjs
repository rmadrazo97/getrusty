// public/js/home.js on a fake DOM with a made-up catalogue: the hero is the last beta entry in
// catalogue order, and each tile shows a 64px icon, tagline, category, status and a Get/View pill.
// Fixture slugs only, so nothing here depends on the real catalogue.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, installDom, until } from './helpers/fake-dom.mjs';

const apps = [
  { slug: 'first-beta', name: 'First beta', status: 'beta', summary: 'The first beta. More text here.', category: 'Utilities', platforms: [], downloads: [] },
  { slug: 'a-placeholder', name: 'A placeholder', status: 'placeholder', summary: 'Nothing built yet. No download.', category: 'Productivity', platforms: [], downloads: [] },
  { slug: 'second-beta', name: 'Second beta', status: 'beta', summary: 'The second beta! It is newer.', category: 'Utilities', platforms: [], downloads: [] },
  { slug: 'a-stable', name: 'A stable one', status: 'stable', summary: 'Stable and done. Really.', category: 'Utilities', platforms: [], downloads: [] },
];

const { document } = installDom();
globalThis.fetch = async () => ({ ok: true, json: async () => ({ version: 1, apps }) });
document.body.append(
  build(document, [
    'div',
    {},
    ['input', { id: 'search', type: 'search' }],
    ['section', { id: 'featured' }],
    ['h2', { id: 'grid-title' }, 'All apps'],
    ['p', { id: 'count' }],
    ['div', { id: 'catalog' }],
  ]),
);
await import('../public/js/home.js');

const featured = document.getElementById('featured');
const grid = document.getElementById('catalog');
await until(() => document.getElementById('count').textContent !== '', 'the grid');

test('the hero is the last beta entry in catalogue order', () => {
  assert.ok(!featured.hidden);
  const hero = featured.querySelector('.hero-card');
  assert.equal(hero.querySelector('h2').textContent, 'Second beta');
  assert.equal(hero.querySelector('.tagline').textContent, 'The second beta!');
  const icon = hero.querySelector('img.app-icon');
  assert.equal(icon.getAttribute('width'), '128');
  assert.ok(icon.classList.contains('glow'));
  const art = hero.querySelector('img.hero-art');
  assert.equal(art.getAttribute('alt'), '');
  assert.equal(art.getAttribute('aria-hidden'), 'true');
  const get = hero.querySelector('a.btn.primary');
  assert.equal(get.textContent, 'Get');
  assert.equal(get.getAttribute('href'), '/app.html?app=second-beta');
  assert.equal(hero.querySelector('.badge .tag').textContent, 'Beta');
});

test('each tile shows a 64px icon, its first sentence as tagline, category, status and a Get or View pill', () => {
  const tiles = grid.querySelectorAll('article.tile');
  assert.equal(tiles.length, apps.length);
  const seen = tiles.map((t) => ({
    name: t.querySelector('h3 a').textContent,
    icon: t.querySelector('img.app-icon').getAttribute('width'),
    tagline: t.querySelector('.tagline').textContent,
    category: t.querySelector('.tag.category').textContent,
    status: t.querySelectorAll('.tag').at(-1).textContent,
    pill: t.querySelector('.pill').textContent,
  }));
  assert.deepEqual(seen, [
    { name: 'First beta', icon: '64', tagline: 'The first beta.', category: 'Utilities', status: 'Beta', pill: 'Get' },
    { name: 'A placeholder', icon: '64', tagline: 'Nothing built yet.', category: 'Productivity', status: 'Placeholder', pill: 'View' },
    { name: 'Second beta', icon: '64', tagline: 'The second beta!', category: 'Utilities', status: 'Beta', pill: 'Get' },
    { name: 'A stable one', icon: '64', tagline: 'Stable and done.', category: 'Utilities', status: 'Stable', pill: 'View' },
  ]);
  for (const t of tiles) assert.equal(t.querySelector('.pill').getAttribute('aria-hidden'), 'true');
});
