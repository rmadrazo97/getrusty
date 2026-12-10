// public/js/home.js on a fake DOM when the catalogue cannot be loaded.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, installDom, until } from './helpers/fake-dom.mjs';

const { document } = installDom();
globalThis.fetch = async () => ({ ok: false, status: 503 });
document.body.append(
  build(document, [
    'div',
    {},
    ['input', { id: 'search', type: 'search' }],
    ['section', { id: 'featured' }],
    ['h2', { id: 'grid-title' }, 'All apps'],
    ['p', { id: 'count' }],
    ['div', { id: 'catalog' }, ['div', { class: 'tile skeleton' }]],
  ]),
);
await import('../public/js/home.js');

const featured = document.getElementById('featured');
await until(() => featured.textContent !== '', 'the featured card');

test('a catalogue that cannot be loaded shows an error and empties the grid', () => {
  assert.equal(featured.querySelector('p').className, 'notice error');
  assert.equal(featured.textContent, 'Could not load the catalogue');
  assert.equal(document.getElementById('catalog').children.length, 0);
});
