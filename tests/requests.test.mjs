// public/js/requests.js and backend.js on a fake DOM. Firebase is not reachable here (no config),
// so loading and sending requests end in their error notices; the form checks run as on the site.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { build, installDom, until } from './helpers/fake-dom.mjs';

const { document } = installDom();
document.body.append(
  build(document, [
    'main',
    {},
    [
      'form',
      { id: 'request-form' },
      ['input', { name: 'alternativeTo' }],
      ['textarea', { name: 'why' }],
      ['input', { type: 'checkbox', name: 'platforms', value: 'macos' }],
      ['input', { type: 'checkbox', name: 'platforms', value: 'linux' }],
      ['button', { type: 'submit' }, 'Send request'],
    ],
    ['div', { id: 'request-notice', hidden: true }],
    ['div', { id: 'requests' }],
  ]),
);
const { backend, clean, LIMITS } = await import('../public/js/backend.js');
await import('../public/js/requests.js');

const form = document.getElementById('request-form');
const notice = document.getElementById('request-notice');
const list = document.getElementById('requests');
await until(() => list.textContent !== '', 'the requests list');

test('the form limits match firestore.rules', () => {
  assert.deepEqual(LIMITS, { name: 80, alternativeTo: 80, why: 1000, title: 120, details: 2000, version: 40, os: 40 });
  assert.equal(clean('  hello  ', 80), 'hello');
  assert.equal(clean('x'.repeat(90), LIMITS.alternativeTo).length, 80);
  assert.equal(clean(null, 10), '');
});

test('without the Hosting config the backend refuses with a clear message', async () => {
  await assert.rejects(backend(), /Firebase config not found/);
  assert.match(list.textContent, /^Could not load requests: Firebase config not found/);
});

test('a request that is too short is refused before anything is sent', async () => {
  form.querySelector('input[name=alternativeTo]').value = 'X';
  form.querySelector('textarea[name=why]').value = 'too heavy';
  await form.dispatch('submit');
  assert.ok(!notice.hidden);
  assert.equal(notice.className, 'notice error');
  assert.equal(notice.textContent, 'Name the app and say in a sentence why Rusty should make a light, fast app for it.');
});

test('a request that cannot be sent says why and keeps the form usable', async () => {
  form.querySelector('input[name=alternativeTo]').value = 'a notes app';
  form.querySelector('textarea[name=why]').value = 'It takes a gigabyte of memory to show text.';
  form.querySelector('input[value=macos]').checked = true;
  await form.dispatch('submit');
  assert.equal(notice.className, 'notice error');
  assert.match(notice.textContent, /^Could not send your request: Firebase config not found/);
  assert.ok(!form.querySelector('button[type=submit]').disabled);
});
