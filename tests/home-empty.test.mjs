// public/js/home.js on a fake DOM when the catalogue has no entries.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, installDom, until } from './helpers/fake-dom.mjs';

const { document } = installDom();
globalThis.fetch = async () => ({ ok: true, json: async () => ({ version: 1, apps: [] }) });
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
await until(() => featured.textContent !== '', 'the featured card');

test('an empty catalogue says so instead of showing a featured card', () => {
  assert.equal(featured.querySelector('.featured-card'), null);
  assert.equal(featured.querySelector('p').className, 'empty');
  assert.equal(featured.textContent, 'Nothing here yet.');
  assert.equal(document.getElementById('catalog').querySelectorAll('article.tile').length, 0);
});
