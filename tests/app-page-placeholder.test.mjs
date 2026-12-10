// public/js/app-page.js for a placeholder entry (no downloads) with a Firebase that answers
// (helpers/fake-firebase.mjs) and no reports yet.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';
import { catalogResponse, installDom, until } from './helpers/fake-dom.mjs';
import { appPageDom, hostingFetch } from './helpers/app-page-dom.mjs';

register('./helpers/firebase-hooks.mjs', import.meta.url);
await import('./helpers/fake-firebase.mjs');

// An entry without downloads, picked by what it has, not by its slug.
const app = (await (await catalogResponse()).json()).apps.find((a) => a.downloads.length === 0);
const { document } = installDom({ search: `?app=${app.slug}`, userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' });
globalThis.fetch = hostingFetch;
appPageDom(document);
await import('../public/js/app-page.js');

const head = document.getElementById('app-head');
const reports = document.getElementById('reports');
await until(() => reports.textContent !== '', 'the reports list');

test('an entry without downloads offers no Get button and no menu', () => {
  const button = head.querySelector('.get button');
  assert.equal(button.textContent, 'No download yet');
  assert.ok(button.disabled);
  assert.equal(head.querySelector('a.btn.primary'), null);
  assert.equal(document.getElementById('other-platforms'), null);
});

test('an app with no reports says so', () => {
  assert.equal(reports.textContent, 'Nothing reported yet.');
});
