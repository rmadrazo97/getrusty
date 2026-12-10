// public/js/requests.js with a Firebase that answers but holds no requests yet: the list shows
// its empty state. Uses the in-memory fake SDK (helpers/fake-firebase.mjs).
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';
import { build, catalogResponse, installDom, until } from './helpers/fake-dom.mjs';

register('./helpers/firebase-hooks.mjs', import.meta.url);
await import('./helpers/fake-firebase.mjs');

const { document } = installDom();
globalThis.location.hostname = 'localhost';
globalThis.fetch = async (url) =>
  url === '/__/firebase/init.json' ? { ok: true, json: async () => ({ projectId: 'demo-getrusty' }) } : catalogResponse();

document.body.append(
  build(document, [
    'main',
    {},
    [
      'form',
      { id: 'request-form' },
      ['input', { name: 'alternativeTo' }],
      ['textarea', { name: 'why' }],
      ['button', { type: 'submit' }, 'Send request'],
    ],
    ['div', { id: 'request-notice', hidden: true }],
    ['div', { id: 'requests' }],
  ]),
);
await import('../public/js/requests.js');

const list = document.getElementById('requests');
await until(() => list.textContent !== '', 'the requests list');

test('with no requests yet the list invites the first one', () => {
  assert.equal(list.querySelectorAll('.row').length, 0);
  assert.equal(list.querySelector('p').className, 'empty');
  assert.equal(list.textContent, 'No requests yet. Be the first.');
});
