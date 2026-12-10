import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { setImmediate as tick } from 'node:timers/promises';
import { ROOT } from '../scripts/guardrails.mjs';

// A minimal stand-in for the browser, enough to load public/js/app-page.js in Node.
class FakeNode {
  constructor(tag = '#text', text = '') {
    this.tag = tag;
    this.children = [];
    this.attrs = {};
    this.className = '';
    this.hidden = false;
    this.ownText = text;
    this.listeners = {};
    this.dataset = {};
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
  addEventListener(type, fn) {
    this.listeners[type] = fn;
  }
  querySelector() {
    return new FakeNode('button');
  }
  querySelectorAll() {
    return [];
  }
}

const catalogText = await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8');

async function openAppPage(search) {
  const byId = {};
  const replaced = [];
  globalThis.Node = FakeNode;
  globalThis.location = { search, hostname: 'getrusty.test' };
  globalThis.history = { replaceState: (_state, _title, url) => replaced.push(url) };
  globalThis.document = {
    title: '',
    createElement: (tag) => new FakeNode(tag),
    createTextNode: (text) => new FakeNode('#text', text),
    getElementById: (id) => (byId[id] ??= new FakeNode('div')),
    querySelectorAll: () => [],
  };
  globalThis.fetch = async (url) => {
    if (url === '/catalog/apps.json') return { ok: true, json: async () => JSON.parse(catalogText) };
    return { ok: false };
  };
  // A fresh module instance per page load: the page reads the address when it loads.
  await import(`../public/js/app-page.js?case=${encodeURIComponent(search)}`);
  for (let i = 0; i < 20; i++) await tick();
  return { head: byId['app-head'], replaced, title: document.title };
}

test('an old maccy-alternative link ends on the Patina page', async () => {
  const page = await openAppPage('?app=maccy-alternative');
  assert.deepEqual(page.replaced, ['/app.html?app=patina']);
  assert.equal(page.title, 'Patina · Rusty');
  assert.match(page.head.textContent, /Patina/);
});

test('an old explain-and-send-screenshots-alternative link ends on the Rusty Shot page', async () => {
  const page = await openAppPage('?app=explain-and-send-screenshots-alternative');
  assert.deepEqual(page.replaced, ['/app.html?app=rusty-shot']);
  assert.equal(page.title, 'Rusty Shot · Rusty');
});

test('a current slug is shown without changing the address', async () => {
  const page = await openAppPage('?app=patina');
  assert.deepEqual(page.replaced, []);
  assert.equal(page.title, 'Patina · Rusty');
});

test('an unknown slug shows "App not found"', async () => {
  const page = await openAppPage('?app=nope');
  assert.deepEqual(page.replaced, []);
  assert.match(page.head.textContent, /App not found/);
});
