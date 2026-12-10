import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { setImmediate as tick } from 'node:timers/promises';
import { ROOT } from '../scripts/guardrails.mjs';

// A minimal stand-in for the browser, enough to load public/js/home.js and render cards in Node.
class FakeNode {
  constructor(tag = '#text', text = '') {
    this.tag = tag;
    this.children = [];
    this.attrs = {};
    this.className = '';
    this.ownText = text;
  }
  get textContent() {
    return this.ownText + this.children.map((c) => c.textContent).join('');
  }
  set textContent(v) {
    this.ownText = String(v);
    this.children = [];
  }
  setAttribute(k, v) {
    this.attrs[k] = String(v);
  }
  append(...nodes) {
    this.children.push(...nodes);
  }
  replaceChildren(...nodes) {
    this.ownText = '';
    this.children = nodes.filter((n) => n !== null && n !== undefined);
  }
  findAll(pred, out = []) {
    if (pred(this)) out.push(this);
    for (const c of this.children) c.findAll(pred, out);
    return out;
  }
}

const catalogText = await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8');
const byId = {};
globalThis.Node = FakeNode;
globalThis.document = {
  createElement: (tag) => new FakeNode(tag),
  createTextNode: (text) => new FakeNode('#text', text),
  getElementById: (id) => (byId[id] ??= new FakeNode('div')),
};
globalThis.fetch = async (url) => {
  if (url === '/catalog/apps.json') return { ok: true, json: async () => JSON.parse(catalogText) };
  return { ok: false };
};

const { appCard, creditLine } = await import('../public/js/catalog.js');

test('the home page lists Patina and Rusty Shot, with no alternative framing', async () => {
  await import('../public/js/home.js');
  for (let i = 0; i < 20; i++) await tick();
  const grid = byId.catalog;
  const names = grid.findAll((n) => n.tag === 'h3').map((n) => n.textContent);
  assert.deepEqual(names, ['Patina', 'Rusty Shot', 'Example: Notes']);
  assert.doesNotMatch(grid.textContent, /alternative|maccy|explain and send screenshots/i);
  const links = grid.findAll((n) => n.tag === 'a').map((n) => n.attrs.href);
  assert.ok(links.includes('/app.html?app=patina'));
  assert.ok(links.includes('/app.html?app=rusty-shot'));
  assert.equal(grid.findAll((n) => n.className === 'credit').length, 0);
});

test('a placeholder card has no download; a beta card links each download', () => {
  const apps = JSON.parse(catalogText).apps;
  const placeholder = appCard(apps.find((a) => a.slug === 'example-notes'));
  assert.equal(placeholder.findAll((n) => n.attrs.disabled === '').length, 1);
  assert.match(placeholder.textContent, /No download yet/);
  const patina = appCard(apps.find((a) => a.slug === 'patina'));
  const downloads = patina.findAll((n) => n.className === 'btn primary');
  assert.equal(downloads.length, 4);
  assert.equal(downloads[0].textContent, 'Download for macOS (Apple Silicon)');
});

test('a credit line names the reused project, its link and licence', () => {
  assert.equal(creditLine({ credit: null }), null);
  const line = creditLine({ credit: { project: 'some-lib', url: 'https://example.org/some-lib', license: 'MIT' } });
  assert.equal(line.className, 'credit');
  assert.match(line.textContent, /some-lib/);
  assert.match(line.textContent, /MIT/);
  assert.equal(line.findAll((n) => n.tag === 'a')[0].attrs.href, 'https://example.org/some-lib');
});
