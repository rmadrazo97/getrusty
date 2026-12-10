import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { ROOT } from '../scripts/guardrails.mjs';
import { downloadLabel } from '../public/js/catalog.js';

const catalog = JSON.parse(await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8'));
const patina = catalog.apps.find((a) => a.slug === 'patina');
const shot = catalog.apps.find((a) => a.slug === 'rusty-shot');
const PATINA_RELEASE = 'https://github.com/rmadrazo97/getrusty/releases/download/patina-v0.2.0/patina-0.2.0-';
const SHOT_RELEASE = 'https://github.com/rmadrazo97/getrusty/releases/download/rusty-shot-v0.2.0/rusty-shot-0.2.0-';
const OTHER_APPS = /maccy|explain and send|chrome|extension|alternative/i;

test('Patina is an original app that lists the four v0.2.0 release assets in order', () => {
  assert.equal(patina.name, 'Patina');
  assert.equal(patina.status, 'beta');
  assert.equal('alternativeTo' in patina, false);
  assert.equal(patina.credit, null);
  assert.deepEqual(patina.platforms, ['macos', 'windows', 'linux']);
  assert.equal(patina.source, 'https://github.com/rmadrazo97/getrusty/tree/main/rewrites/patina');
  assert.deepEqual(patina.downloads, [
    { platform: 'macos', url: `${PATINA_RELEASE}macos-arm64.zip` },
    { platform: 'macos', url: `${PATINA_RELEASE}macos-x86_64.zip` },
    { platform: 'windows', url: `${PATINA_RELEASE}windows-x86_64.zip` },
    { platform: 'linux', url: `${PATINA_RELEASE}linux-x86_64.tar.gz` },
  ]);
});

test('the Patina summary describes the clipboard manager and names no other app', () => {
  for (const feature of [/clipboard manager/, /history/, /search/, /pinning/, /global hotkey/, /paste/, /light, fast/]) {
    assert.match(patina.summary, feature);
  }
  assert.doesNotMatch(patina.summary, OTHER_APPS);
  assert.doesNotMatch(patina.summary, /requested|not built/i);
  assert.match(patina.summary, /v0\.2\.0 \(beta\) for macOS \(Apple Silicon and Intel\), Windows and Linux/);
  assert.match(patina.summary, /unsigned/);
  assert.match(patina.summary, /System Settings → Privacy & Security → Open Anyway/);
});

test('Rusty Shot is an original app that lists the four v0.2.0 release assets', () => {
  assert.equal(shot.name, 'Rusty Shot');
  assert.equal(shot.status, 'beta');
  assert.equal('alternativeTo' in shot, false);
  assert.equal(shot.credit, null);
  assert.equal(shot.source, 'https://github.com/rmadrazo97/getrusty/tree/main/rewrites/rusty-shot');
  assert.deepEqual(shot.downloads, [
    { platform: 'macos', url: `${SHOT_RELEASE}macos-aarch64.zip` },
    { platform: 'macos', url: `${SHOT_RELEASE}macos-x86_64.zip` },
    { platform: 'windows', url: `${SHOT_RELEASE}windows-x86_64.zip` },
    { platform: 'linux', url: `${SHOT_RELEASE}linux-x86_64.tar.gz` },
  ]);
});

test('the Rusty Shot summary covers capture, mark-up, copy and save and names no other app', () => {
  for (const word of [/capture/i, /mark it up/, /copy/, /save/]) assert.match(shot.summary, word);
  assert.doesNotMatch(shot.summary, OTHER_APPS);
});

test('the catalogue has exactly two entries, Patina and Rusty Shot', () => {
  assert.deepEqual(catalog.apps.map((a) => a.slug), ['patina', 'rusty-shot']);
  assert.equal(catalog.apps.some((a) => a.slug === 'example-notes' || a.name === 'Example: Notes'), false);
});

test('no entry has an alternativeTo field', () => {
  for (const app of catalog.apps) assert.equal('alternativeTo' in app, false, app.slug);
});

test('each download gets a distinct label; macOS ones name the chip', () => {
  for (const app of [patina, shot]) {
    const labels = app.downloads.map(downloadLabel);
    assert.deepEqual(labels, [
      'Download for macOS (Apple Silicon)',
      'Download for macOS (Intel)',
      'Download for Windows',
      'Download for Linux',
    ]);
    assert.equal(new Set(labels).size, labels.length);
  }
});
