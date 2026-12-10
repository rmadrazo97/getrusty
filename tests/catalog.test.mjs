import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { ROOT } from '../scripts/guardrails.mjs';
import { currentSlug, downloadLabel } from '../public/js/catalog.js';

const catalog = JSON.parse(await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8'));
const patina = catalog.apps.find((a) => a.slug === 'patina');
const shot = catalog.apps.find((a) => a.slug === 'rusty-shot');
const RELEASE = 'https://github.com/rmadrazo97/getrusty/releases/download/maccy-alternative-v0.1.0/maccy-alternative-0.1.0-';

test('the two apps are Patina and Rusty Shot, and the old slugs are gone', () => {
  assert.equal(patina.name, 'Patina');
  assert.equal(shot.name, 'Rusty Shot');
  for (const app of [patina, shot]) assert.ok(!('alternativeTo' in app), app.slug);
  for (const old of ['maccy-alternative', 'explain-and-send-screenshots-alternative']) {
    assert.ok(!catalog.apps.some((a) => a.slug === old), old);
  }
});

test('old app-page slugs resolve to the renamed apps', () => {
  assert.equal(currentSlug('maccy-alternative'), 'patina');
  assert.equal(currentSlug('explain-and-send-screenshots-alternative'), 'rusty-shot');
  assert.equal(currentSlug('patina'), 'patina');
  assert.equal(currentSlug('example-notes'), 'example-notes');
  assert.equal(currentSlug('toString'), 'toString');
});

test('Patina lists the v0.1.0 beta downloads in order', () => {
  assert.equal(patina.status, 'beta');
  assert.deepEqual(patina.platforms, ['macos', 'windows', 'linux']);
  assert.equal(patina.source, 'https://github.com/rmadrazo97/getrusty/tree/main/rewrites/maccy-alternative');
  assert.deepEqual(patina.downloads, [
    { platform: 'macos', url: `${RELEASE}macos-arm64.zip` },
    { platform: 'macos', url: `${RELEASE}macos-x86_64.zip` },
    { platform: 'windows', url: `${RELEASE}windows-x86_64.zip` },
    { platform: 'linux', url: `${RELEASE}linux-x86_64.tar.gz` },
  ]);
});

test('the Patina summary describes the beta, not a request', () => {
  assert.doesNotMatch(patina.summary, /requested|not built|macOS first/i);
  assert.match(patina.summary, /v0\.1\.0 \(beta\) for macOS \(Apple Silicon and Intel\), Windows and Linux/);
  assert.match(patina.summary, /unsigned/);
  assert.match(patina.summary, /System Settings → Privacy & Security → Open Anyway/);
  assert.match(patina.summary, /Patina/);
  assert.match(patina.summary, /history/);
  assert.match(patina.summary, /search/);
  assert.match(patina.summary, /pin/);
  assert.match(patina.summary, /global hotkey/);
  assert.match(patina.summary, /paste/);
  assert.equal(patina.credit, null);
});

test('Rusty Shot keeps its v0.1.0 downloads and source, and its summary drops the independent-build note', () => {
  const release = 'https://github.com/rmadrazo97/getrusty/releases/download/explain-and-send-screenshots-alternative-v0.1.0/explain-and-send-screenshots-alternative-0.1.0-';
  assert.equal(shot.status, 'beta');
  assert.equal(shot.source, 'https://github.com/rmadrazo97/getrusty/tree/main/rewrites/explain-and-send-screenshots-alternative');
  assert.deepEqual(
    shot.downloads.map((d) => d.url),
    [`${release}macos-aarch64.zip`, `${release}macos-x86_64.zip`, `${release}windows-x86_64.zip`, `${release}linux-x86_64.tar.gz`],
  );
  assert.match(shot.summary, /region/);
  assert.match(shot.summary, /tray/);
  assert.doesNotMatch(shot.summary, /independent build|browser extension/i);
});

test('each download gets a distinct label; macOS ones name the chip', () => {
  const labels = patina.downloads.map(downloadLabel);
  assert.deepEqual(labels, [
    'Download for macOS (Apple Silicon)',
    'Download for macOS (Intel)',
    'Download for Windows',
    'Download for Linux',
  ]);
  assert.equal(new Set(labels).size, labels.length);
});
