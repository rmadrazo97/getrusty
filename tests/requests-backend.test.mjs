// public/js/requests.js and backend.js with a Firebase that answers: an in-memory fake SDK
// (helpers/fake-firebase.mjs) loaded in place of gstatic's. Covers the list, votes and sending.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { test } from 'node:test';
import { build, catalogResponse, installDom, until } from './helpers/fake-dom.mjs';

register('./helpers/firebase-hooks.mjs', import.meta.url);
const { state } = await import('./helpers/fake-firebase.mjs');

const { document } = installDom();
// Served locally, as by `firebase emulators:start`, with the Hosting config available.
globalThis.location.hostname = 'localhost';
globalThis.fetch = async (url) =>
  url === '/__/firebase/init.json' ? { ok: true, json: async () => ({ projectId: 'demo-getrusty' }) } : catalogResponse();

state.docs.set('requests/a', { alternativeTo: 'a notes app', why: 'Too heavy for notes.', platforms: ['macos', 'linux'] });
state.docs.set('requests/b', { alternativeTo: 'a chat app', why: 'It uses a gigabyte.' });
state.docs.set('requests/b/votes/someone', { at: 1 });
state.docs.set('requests/b/votes/visitor-1', { at: 1 });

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
      ['button', { type: 'submit' }, 'Send request'],
    ],
    ['div', { id: 'request-notice', hidden: true }],
    ['div', { id: 'requests' }],
  ]),
);
const { visitorId } = await import('../public/js/backend.js');
await import('../public/js/requests.js');

const form = document.getElementById('request-form');
const notice = document.getElementById('request-notice');
const list = document.getElementById('requests');
await until(() => list.querySelectorAll('.row').length === 2, 'the requests list');

const rows = () => list.querySelectorAll('.row');
const titled = (title) => rows().find((r) => r.querySelector('h3').textContent === title);

test('on localhost the backend talks to the emulators and signs the visitor in anonymously', async () => {
  assert.deepEqual(state.emulator, { firestore: '127.0.0.1:8080', auth: 'http://127.0.0.1:9099' });
  assert.equal(await visitorId(), 'visitor-1');
});

test('requests are listed by votes, with their platforms and the visitor own vote', () => {
  assert.deepEqual(
    rows().map((r) => r.querySelector('h3').textContent),
    ['Alternative to a chat app', 'Alternative to a notes app'],
  );
  const chat = titled('Alternative to a chat app');
  assert.equal(chat.querySelector('.count').textContent, '2');
  const voted = chat.querySelector('button');
  assert.equal(voted.textContent, 'Voted');
  assert.equal(voted.getAttribute('aria-pressed'), 'true');
  const notes = titled('Alternative to a notes app');
  assert.equal(notes.querySelector('.tag').textContent, 'macos, linux');
  assert.equal(notes.querySelector('p').textContent, 'Too heavy for notes.');
  assert.equal(notes.querySelector('button').getAttribute('aria-pressed'), 'false');
});

test('a vote is saved, and pressing again takes it back', async () => {
  await titled('Alternative to a notes app').querySelector('button').click();
  await until(() => state.docs.has('requests/a/votes/visitor-1'), 'the vote');
  await until(() => titled('Alternative to a notes app')?.querySelector('button').textContent === 'Voted', 'the vote shown');

  await titled('Alternative to a chat app').querySelector('button').click();
  await until(() => !state.docs.has('requests/b/votes/visitor-1'), 'the vote taken back');
  await until(() => titled('Alternative to a chat app')?.querySelector('button').textContent === 'Vote', 'the vote shown');
});

test('a vote that cannot be saved says why and keeps the button usable', async () => {
  state.failWrites = true;
  const button = titled('Alternative to a chat app').querySelector('button');
  await button.click();
  await until(() => !notice.hidden, 'the notice');
  state.failWrites = false;
  assert.equal(notice.className, 'notice error');
  assert.equal(notice.textContent, 'Could not save your vote: permission denied');
  assert.ok(!button.disabled);
});

test('a request is sent with its platforms, the form clears and the list shows it', async () => {
  form.querySelector('input[name=alternativeTo]').value = 'a music player';
  form.querySelector('textarea[name=why]').value = 'It plays music with a browser inside.';
  form.querySelector('input[value=macos]').checked = true;
  await form.dispatch('submit');
  await until(() => titled('Alternative to a music player'), 'the new request');
  const sent = [...state.docs.values()].find((d) => d.alternativeTo === 'a music player');
  assert.deepEqual(sent, { alternativeTo: 'a music player', why: 'It plays music with a browser inside.', platforms: ['macos'], createdAt: 'server-time' });
  assert.equal(notice.className, 'notice');
  assert.equal(notice.textContent, 'Thanks. Your request is listed below; ask others to vote for it.');
  assert.equal(form.querySelector('input[name=alternativeTo]').value, '');
  assert.ok(!form.querySelector('button[type=submit]').disabled);
});
