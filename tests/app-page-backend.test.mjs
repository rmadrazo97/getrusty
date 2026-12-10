// public/js/app-page.js with a Firebase that answers (helpers/fake-firebase.mjs in place of
// gstatic's SDK), on a Mac whose chip is unknown: both macOS builds lead, reports are listed and sent.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';
import { catalogResponse, installDom, until } from './helpers/fake-dom.mjs';
import { appPageDom, hostingFetch } from './helpers/app-page-dom.mjs';

register('./helpers/firebase-hooks.mjs', import.meta.url);
const { state } = await import('./helpers/fake-firebase.mjs');

// A beta entry with both macOS builds and another entry, picked by what they have, not by slug.
const catalogue = (await (await catalogResponse()).json()).apps;
const app = catalogue.find((a) => a.status === 'beta' && a.downloads.filter((d) => d.platform === 'macos').length === 2);
const other = catalogue.find((a) => a.slug !== app.slug);
const { document } = installDom({ search: `?app=${app.slug}`, userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)' });
// The browser refuses the chip hint: the page must still render, with the chip unknown.
globalThis.navigator.userAgentData.getHighEntropyValues = async () => {
  throw new Error('not allowed');
};
globalThis.fetch = hostingFetch;
state.docs.set('reports/r1', { app: app.slug, kind: 'bug', title: 'Crash on paste', details: 'It quits when I paste an image.' });
state.docs.set('reports/r2', { app: app.slug, kind: 'feature', title: 'Pinned items', details: 'Keep some entries at the top.' });
state.docs.set('reports/r3', { app: other.slug, kind: 'bug', title: 'Other app', details: 'Not listed on this page.' });

appPageDom(document);
await import('../public/js/app-page.js');

const head = document.getElementById('app-head');
const form = document.getElementById('report-form');
const notice = document.getElementById('report-notice');
const reports = document.getElementById('reports');
await until(() => reports.querySelectorAll('.row').length === 2, 'the reports list');

test('with the chip unknown, both macOS builds lead and every download stays in the menu', () => {
  const get = head.querySelectorAll('a.btn.primary');
  assert.deepEqual(
    get.map((a) => a.textContent),
    ['Get for Apple Silicon', 'Get for Intel'],
  );
  assert.match(get[0].getAttribute('href'), /macos-arm64\.zip$/);
  assert.match(get[1].getAttribute('href'), /macos-x86_64\.zip$/);
  assert.equal(get[0].getAttribute('aria-label'), 'Download for macOS (Apple Silicon)');
  assert.deepEqual(
    document.getElementById('other-platforms').querySelectorAll('a').map((a) => a.getAttribute('href')),
    app.downloads.map((d) => d.url),
  );
});

test('only this app reports are listed, each tagged bug or feature', () => {
  const rows = reports.querySelectorAll('.row');
  assert.deepEqual(
    rows.map((r) => [r.querySelector('.tag').textContent, r.querySelector('h3').textContent, r.querySelector('p').textContent]),
    [
      ['Bug', 'Crash on paste', 'It quits when I paste an image.'],
      ['Feature', 'Pinned items', 'Keep some entries at the top.'],
    ],
  );
});

test('a bug report is sent with its version and OS, then listed', async () => {
  form.querySelector('input[name=title]').value = 'History is empty';
  form.querySelector('textarea[name=details]').value = 'After a restart the clipboard history is gone.';
  form.querySelector('input[name=version]').value = '0.1.0';
  form.querySelector('input[name=os]').value = 'macOS 15';
  await form.dispatch('submit');
  await until(() => reports.querySelectorAll('.row').length === 3, 'the new report');
  const sent = [...state.docs.values()].find((d) => d.title === 'History is empty');
  assert.deepEqual(sent, {
    app: app.slug,
    kind: 'bug',
    title: 'History is empty',
    details: 'After a restart the clipboard history is gone.',
    createdAt: 'server-time',
    version: '0.1.0',
    os: 'macOS 15',
  });
  assert.equal(notice.className, 'notice');
  assert.equal(notice.textContent, 'Thanks. It is on its way to the factory that maintains this app.');
  assert.equal(form.querySelector('input[name=title]').value, '');
  assert.ok(!form.querySelector('button[type=submit]').disabled);
});

test('a feature request is sent without version or OS', async () => {
  await document.querySelectorAll('[data-kind]')[1].click();
  form.querySelector('input[name=title]').value = 'Search history';
  form.querySelector('textarea[name=details]').value = 'Let me type to filter the list.';
  await form.dispatch('submit');
  await until(() => reports.querySelectorAll('.row').length === 4, 'the new request');
  const sent = [...state.docs.values()].find((d) => d.title === 'Search history');
  assert.deepEqual(sent, { app: app.slug, kind: 'feature', title: 'Search history', details: 'Let me type to filter the list.', createdAt: 'server-time' });
});
