// public/js/home.js on a fake DOM: Discover's featured card, the tile grid, search and category.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, catalogResponse, installDom, until } from './helpers/fake-dom.mjs';

const { document } = installDom({ search: '?category=Utilities' });
document.body.append(
  build(document, [
    'div',
    {},
    ['input', { id: 'search', type: 'search' }],
    [
      'nav',
      { 'aria-label': 'Main' },
      ['a', { href: '/', 'aria-current': 'page' }, 'Discover'],
      ['a', { href: '/?category=Productivity' }, 'Productivity'],
      ['a', { href: '/?category=Utilities' }, 'Utilities'],
    ],
    ['section', { id: 'featured' }],
    ['h2', { id: 'grid-title' }, 'All apps'],
    ['p', { id: 'count' }],
    ['div', { id: 'catalog' }],
  ]),
);
const apps = (await (await catalogResponse()).json()).apps;
await import('../public/js/home.js');

const grid = document.getElementById('catalog');
const search = document.getElementById('search');
const utilities = apps.filter((a) => a.category === 'Utilities');
await until(() => document.getElementById('count').textContent !== '', 'the grid');

test('?category= sets the grid title and marks that category as the current page', () => {
  assert.equal(document.getElementById('grid-title').textContent, 'Utilities');
  const current = document.querySelectorAll('nav[aria-label="Main"] a[aria-current=page]');
  assert.deepEqual(current.map((a) => a.textContent), ['Utilities']);
});

test('the featured card links to a real catalogue entry', () => {
  const card = document.querySelector('#featured .featured-card');
  assert.ok(card);
  const view = card.querySelector('a.btn');
  const slug = new URL(view.getAttribute('href'), 'https://x.example').searchParams.get('app');
  assert.ok(apps.some((a) => a.slug === slug));
});

test('the grid shows one tile per app in the category, with a count', () => {
  const tiles = grid.querySelectorAll('article.tile');
  assert.equal(tiles.length, utilities.length);
  assert.equal(document.getElementById('count').textContent, `${utilities.length} apps`);
  for (const t of tiles) assert.equal(t.querySelector('img.app-icon').getAttribute('alt'), '');
});

test('search filters the tiles and shows an empty state when nothing matches', async () => {
  search.value = 'no such app anywhere';
  await search.dispatch('input');
  assert.equal(grid.querySelectorAll('article.tile').length, 0);
  assert.equal(document.getElementById('count').textContent, '0 apps');
  assert.match(grid.textContent, /No apps match your search\./);
  search.value = utilities[0].name;
  await search.dispatch('input');
  assert.equal(grid.querySelectorAll('article.tile').length, 1);
  assert.equal(document.getElementById('count').textContent, '1 app');
});
