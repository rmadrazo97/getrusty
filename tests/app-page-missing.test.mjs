// public/js/app-page.js for a slug the catalogue does not list.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { installDom, until } from './helpers/fake-dom.mjs';
import { appPageDom } from './helpers/app-page-dom.mjs';

const { document } = installDom({ search: '?app=no-such-app' });
appPageDom(document);
await import('../public/js/app-page.js');

const head = document.getElementById('app-head');
await until(() => head.textContent !== '', 'the head panel');

test('an unknown app says it was not found, links back to Discover and hides the forms', () => {
  assert.equal(head.querySelector('h1').textContent, 'App not found');
  assert.equal(head.querySelector('a').getAttribute('href'), '/');
  assert.ok(document.getElementById('feedback').hidden);
  assert.ok(document.getElementById('reports-section').hidden);
});
