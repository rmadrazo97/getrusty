// public/js/shell.js on a fake DOM: the narrow-screen menu button and Chromium-only refraction.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, installDom } from './helpers/fake-dom.mjs';

const { document, mediaListeners } = installDom({ brands: [{ brand: 'Chromium', version: '131' }] });
document.body.append(
  build(document, [
    'aside',
    { id: 'sidebar', class: 'sidebar glass large' },
    ['button', { class: 'menu-btn', type: 'button', 'aria-label': 'Open menu', 'aria-expanded': 'false', 'aria-controls': 'site-menu' }],
    ['div', { id: 'site-menu', class: 'sidebar-menu' }, ['nav', { 'aria-label': 'Main' }, ['a', { href: '/requests.html' }, 'Requests']]],
  ]),
);
await import('../public/js/shell.js');

const sidebar = document.getElementById('sidebar');
const button = sidebar.querySelector('.menu-btn');
const link = document.querySelector('#site-menu a');
const isOpen = () => button.getAttribute('aria-expanded') === 'true' && sidebar.classList.contains('open');
const isClosed = () => button.getAttribute('aria-expanded') === 'false' && !sidebar.classList.contains('open');

test('the menu button opens and closes the menu and reports it in aria-expanded', async () => {
  assert.ok(isClosed());
  await button.click();
  assert.ok(isOpen());
  await button.click();
  assert.ok(isClosed());
});

test('Escape closes the open menu and puts focus back on the menu button', async () => {
  await button.click();
  link.focus();
  await link.dispatch('keydown', { key: 'Escape' });
  assert.ok(isClosed());
  assert.equal(document.activeElement, button);
});

test('Escape does nothing while the menu is closed', async () => {
  link.focus();
  await link.dispatch('keydown', { key: 'Escape' });
  assert.ok(isClosed());
  assert.equal(document.activeElement, link);
});

test('following a menu link closes the menu', async () => {
  await button.click();
  await link.click();
  assert.ok(isClosed());
});

test('going back to the wide layout drops the open state', async () => {
  await button.click();
  const wide = mediaListeners.find((l) => l.query === '(min-width: 800px)');
  wide.fn({ matches: false });
  assert.ok(isOpen());
  wide.fn({ matches: true });
  assert.ok(isClosed());
});

test('Chromium without reduced transparency gets the refraction filter', () => {
  assert.ok(document.documentElement.classList.contains('refract'));
  const filter = document.getElementById('rusty-refract');
  assert.ok(filter);
  assert.equal(filter.namespaceURI, 'http://www.w3.org/2000/svg');
  assert.equal(filter.closest('svg').getAttribute('aria-hidden'), 'true');
});
