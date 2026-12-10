import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setImmediate as tick } from 'node:timers/promises';

// A minimal stand-in for the browser, enough to load public/js/requests.js in Node.
class FakeNode {
  constructor(tag = '#text', text = '') {
    this.tag = tag;
    this.children = [];
    this.attrs = {};
    this.className = '';
    this.hidden = false;
    this.ownText = text;
    this.listeners = {};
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
}

test('the requests page shows an error when the backend is not available', async () => {
  const byId = {};
  globalThis.Node = FakeNode;
  globalThis.location = { search: '', hostname: 'getrusty.test' };
  globalThis.document = {
    createElement: (tag) => new FakeNode(tag),
    createTextNode: (text) => new FakeNode('#text', text),
    getElementById: (id) => (byId[id] ??= new FakeNode('div')),
  };
  globalThis.fetch = async () => ({ ok: false });
  await import('../public/js/requests.js');
  for (let i = 0; i < 20; i++) await tick();
  assert.match(byId.requests.textContent, /Could not load requests/);
  assert.equal(typeof byId['request-form'].listeners.submit, 'function');
});
