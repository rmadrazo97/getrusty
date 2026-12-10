// public/js/app-page.js on a phone (no build for its OS): Get opens the Other platforms menu,
// which still lists every download. Firebase is not reachable here, so reports end in an error.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { catalogResponse, installDom, until } from './helpers/fake-dom.mjs';
import { appPageDom } from './helpers/app-page-dom.mjs';

// Any beta entry with downloads, picked by what it has, not by its slug.
const app = (await (await catalogResponse()).json()).apps.find((a) => a.status === 'beta' && a.downloads.length > 0);
const { document } = installDom({
  search: `?app=${app.slug}`,
  userAgent: 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36',
});
appPageDom(document);
await import('../public/js/app-page.js');

const head = document.getElementById('app-head');
const reports = document.getElementById('reports');
await until(() => reports.textContent.startsWith('Could not load reports'), 'the reports list');

test('with no build for this OS, Get opens the menu of every download', async () => {
  assert.equal(head.querySelector('a.btn.primary'), null);
  const toggles = head.querySelectorAll('button[aria-controls=other-platforms]');
  assert.deepEqual(
    toggles.map((b) => b.textContent),
    ['Get', 'Other platforms'],
  );
  const [get] = toggles;
  const menu = document.getElementById('other-platforms');
  assert.ok(menu.hidden);
  assert.deepEqual(
    menu.querySelectorAll('a').map((a) => a.getAttribute('href')),
    app.downloads.map((d) => d.url),
  );

  await get.click();
  assert.ok(!menu.hidden);
  for (const t of toggles) assert.equal(t.getAttribute('aria-expanded'), 'true');
  await menu.querySelector('a').dispatch('keydown', { key: 'Escape' });
  assert.ok(menu.hidden);
  assert.equal(document.activeElement, get);
  for (const t of toggles) assert.equal(t.getAttribute('aria-expanded'), 'false');
});

test('a phone has no detected platform, and the line under Get says so', () => {
  assert.equal(head.querySelector('.get-lead p.detected').textContent, 'Platform not detected');
});
