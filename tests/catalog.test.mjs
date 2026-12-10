import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { ROOT } from '../scripts/guardrails.mjs';
import { downloadLabel } from '../public/js/catalog.js';

const catalog = JSON.parse(await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8'));
const maccy = catalog.apps.find((a) => a.slug === 'maccy-alternative');
const RELEASE = 'https://github.com/rmadrazo97/getrusty/releases/download/maccy-alternative-v0.1.0/maccy-alternative-0.1.0-';

test('the Maccy alternative lists the v0.1.0 beta downloads in order', () => {
  assert.equal(maccy.status, 'beta');
  assert.deepEqual(maccy.platforms, ['macos', 'windows', 'linux']);
  assert.equal(maccy.source, 'https://github.com/rmadrazo97/getrusty/tree/main/rewrites/maccy-alternative');
  assert.deepEqual(maccy.downloads, [
    { platform: 'macos', url: `${RELEASE}macos-arm64.zip` },
    { platform: 'macos', url: `${RELEASE}macos-x86_64.zip` },
    { platform: 'windows', url: `${RELEASE}windows-x86_64.zip` },
    { platform: 'linux', url: `${RELEASE}linux-x86_64.tar.gz` },
  ]);
});

test('the Maccy alternative summary describes the beta, not a request', () => {
  assert.doesNotMatch(maccy.summary, /requested|not built|macOS first/i);
  assert.match(maccy.summary, /v0\.1\.0 \(beta\) for macOS \(Apple Silicon and Intel\), Windows and Linux/);
  assert.match(maccy.summary, /unsigned/);
  assert.match(maccy.summary, /System Settings → Privacy & Security → Open Anyway/);
  assert.match(maccy.summary, /Maccy alternative/);
});

test('each download gets a distinct label; macOS ones name the chip', () => {
  const labels = maccy.downloads.map(downloadLabel);
  assert.deepEqual(labels, [
    'Download for macOS (Apple Silicon)',
    'Download for macOS (Intel)',
    'Download for Windows',
    'Download for Linux',
  ]);
  assert.equal(new Set(labels).size, labels.length);
});
