// public/js/home.js on a fake DOM with a made-up catalogue that has no beta entry: the hero is
// hidden and only the tiles show.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, installDom, until } from './helpers/fake-dom.mjs';

const apps = [
  { slug: 'only-placeholder', name: 'Only placeholder', status: 'placeholder', summary: 'Not built. No download.', category: 'Utilities', platforms: [], downloads: [] },
  { slug: 'only-stable', name: 'Only stable', status: 'stable', summary: 'Done. Shipped.', category: 'Utilities', platforms: [], downloads: [] },
];

const { document } = installDom();
globalThis.fetch = async () => ({ ok: true, json: async () => ({ version: 1, apps }) });
document.body.append(
  build(document, [
    'div',
    {},
    ['input', { id: 'search', type: 'search' }],
    ['section', { id: 'featured' }, ['p', { class: 'empty' }, 'Loading the catalogue…']],
    ['h2', { id: 'grid-title' }, 'All apps'],
    ['p', { id: 'count' }],
    ['div', { id: 'catalog' }],
  ]),
);
await import('../public/js/home.js');

const featured = document.getElementById('featured');
await until(() => document.getElementById('count').textContent !== '', 'the grid');

test('with no beta entry the hero is hidden and only the tiles show', () => {
  assert.ok(featured.hidden);
  assert.equal(featured.children.length, 0);
  const tiles = document.getElementById('catalog').querySelectorAll('article.tile');
  assert.equal(tiles.length, 2);
  assert.deepEqual(tiles.map((t) => t.querySelector('.pill').textContent), ['View', 'View']);
});
