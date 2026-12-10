// public/js/app-page.js on a fake DOM: the head panel, the Get button and Other platforms menu,
// the catalogue stats and the bug/feature form. Firebase is not reachable here (no config), so
// loading and sending reports end in their error notices.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { iconFor } from '../public/js/logic.js';
import { build, catalogResponse, installDom, until } from './helpers/fake-dom.mjs';

// A beta entry with one Intel macOS build, picked by what it has, not by its slug.
const app = (await (await catalogResponse()).json()).apps.find(
  (a) => a.status === 'beta' && a.downloads.filter((d) => d.platform === 'macos' && /x86_64/.test(d.url)).length === 1,
);

// An Intel Mac without a chip hint in the user agent: the hint says x86, so one macOS build leads.
const { document } = installDom({
  search: `?app=${app.slug}`,
  userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)',
  architecture: 'x86',
});
document.body.append(
  build(document, [
    'main',
    {},
    ['div', { id: 'app-head' }],
    [
      'section',
      { id: 'feedback' },
      ['button', { 'data-kind': 'bug', 'aria-selected': 'true' }, 'Report a bug'],
      ['button', { 'data-kind': 'feature', 'aria-selected': 'false' }, 'Request a feature'],
      [
        'form',
        { id: 'report-form' },
        ['input', { name: 'title' }],
        ['textarea', { name: 'details' }],
        ['label', { 'data-only': 'bug' }, ['input', { name: 'version' }]],
        ['label', { 'data-only': 'bug' }, ['input', { name: 'os' }]],
        ['button', { type: 'submit' }, 'Send bug report'],
      ],
      ['div', { id: 'report-notice', hidden: true }],
    ],
    ['section', { id: 'reports-section' }, ['div', { id: 'reports' }]],
  ]),
);
await import('../public/js/app-page.js');

const head = document.getElementById('app-head');
const form = document.getElementById('report-form');
const notice = document.getElementById('report-notice');
const reports = document.getElementById('reports');
await until(() => reports.textContent.startsWith('Could not load reports'), 'the reports list');

test('the head panel shows the glowing 128px icon, the name and the status, and no alternativeTo', () => {
  assert.equal(head.querySelector('h1').textContent, app.name);
  const icon = head.querySelector('img.app-icon');
  assert.equal(icon.getAttribute('src'), iconFor(app.slug));
  assert.equal(icon.getAttribute('width'), '128');
  assert.ok(icon.classList.contains('glow'));
  assert.equal(head.querySelector('.tags .tag').textContent, 'Beta');
  assert.equal(head.querySelector('.alt'), null);
  assert.doesNotMatch(head.textContent, /Alternative to/);
  assert.equal(document.title, `${app.name} · Rusty`);
});

test('the detected platform shows under Get, and Other platforms is a small glass menu', () => {
  const lead = head.querySelector('.get .get-lead');
  assert.equal(lead.querySelector('a.btn.primary').textContent, 'Get');
  assert.equal(lead.querySelector('p.detected').textContent, 'Detected: macOS (Intel)');
  const menu = document.getElementById('other-platforms');
  assert.ok(menu.classList.contains('glass'));
  assert.ok(menu.classList.contains('small'));
});

test('Get points at the build for this machine and Other platforms lists every download', async () => {
  const get = head.querySelectorAll('a.btn.primary');
  assert.equal(get.length, 1);
  assert.equal(get[0].textContent, 'Get');
  assert.match(get[0].getAttribute('href'), /macos-x86_64\.zip$/);
  assert.equal(get[0].getAttribute('aria-label'), 'Download for macOS (Intel)');

  const other = head.querySelector('button[aria-controls=other-platforms]');
  const menu = document.getElementById('other-platforms');
  assert.equal(other.textContent, 'Other platforms');
  assert.ok(menu.hidden);
  assert.deepEqual(
    menu.querySelectorAll('a').map((a) => a.getAttribute('href')),
    app.downloads.map((d) => d.url),
  );

  await other.click();
  assert.ok(!menu.hidden);
  assert.equal(other.getAttribute('aria-expanded'), 'true');
  await menu.querySelector('a').dispatch('keydown', { key: 'Escape' });
  assert.ok(menu.hidden);
  assert.equal(document.activeElement, other);

  await other.click();
  await menu.querySelector('a').click();
  assert.ok(menu.hidden);

  await other.click();
  await document.body.click();
  assert.ok(menu.hidden);
  assert.equal(other.getAttribute('aria-expanded'), 'false');
});

test('the stats row shows only catalogue data', () => {
  const labels = head.querySelectorAll('dl.stats dt').map((d) => d.textContent);
  assert.ok(labels.length > 0);
  for (const l of labels) assert.match(l, /^(Status|Version|Platforms|Category|Licence\/Credit|Source)$/);
  assert.doesNotMatch(head.textContent, /rating|review|stars|downloads? count/i);
});

test('the feedback tabs switch the form between bug and feature', async () => {
  const [bug, feature] = document.querySelectorAll('[data-kind]');
  const submit = form.querySelector('button[type=submit]');
  await feature.click();
  assert.equal(feature.getAttribute('aria-selected'), 'true');
  assert.equal(bug.getAttribute('aria-selected'), 'false');
  assert.ok(form.querySelectorAll('[data-only=bug]').every((f) => f.hidden));
  assert.equal(submit.textContent, 'Send feature request');
  await bug.click();
  assert.ok(form.querySelectorAll('[data-only=bug]').every((f) => !f.hidden));
  assert.equal(submit.textContent, 'Send bug report');
});

test('a report that is too short is refused before anything is sent', async () => {
  form.querySelector('input[name=title]').value = 'Bug';
  form.querySelector('textarea[name=details]').value = 'short';
  await form.dispatch('submit');
  assert.ok(!notice.hidden);
  assert.equal(notice.className, 'notice error');
  assert.equal(notice.textContent, 'Give a short title and a few words of detail.');
});

test('a report that cannot be sent says why and keeps the form usable', async () => {
  form.querySelector('input[name=title]').value = 'History is empty';
  form.querySelector('textarea[name=details]').value = 'After a restart the clipboard history is gone.';
  await form.dispatch('submit');
  assert.equal(notice.className, 'notice error');
  assert.match(notice.textContent, /^Could not send it: Firebase config not found/);
  assert.ok(!form.querySelector('button[type=submit]').disabled);
  assert.equal(form.querySelector('input[name=title]').value, 'History is empty');
});
