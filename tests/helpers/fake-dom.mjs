// A tiny stand-in for the browser DOM, just enough to load the site's page modules in Node and
// drive them: elements, text, attributes, events (with bubbling), a small selector matcher and
// FormData. No dependency: the site has none, and neither do its tests.
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT } from '../../scripts/guardrails.mjs';

export class FakeNode {
  parent = null;
}

class FakeText extends FakeNode {
  constructor(data) {
    super();
    this.data = String(data);
  }
  get textContent() {
    return this.data;
  }
}

/** One simple selector part: tag, .class, #id, [attr] and [attr=value] / [attr="value"]. */
function matchesPart(node, part) {
  if (!(node instanceof FakeElement)) return false;
  const re = /^([a-z0-9-]*)((?:\.[\w-]+|#[\w-]+|\[[^\]]+\])*)$/i;
  const m = re.exec(part);
  if (!m) throw new Error(`fake-dom: unsupported selector ${part}`);
  if (m[1] && node.tagName !== m[1].toUpperCase()) return false;
  for (const [, cls, id, attr] of m[2].matchAll(/\.([\w-]+)|#([\w-]+)|\[([^\]]+)\]/g)) {
    if (cls && !node.classList.contains(cls)) return false;
    if (id && node.id !== id) return false;
    if (attr) {
      const [name, raw] = attr.split('=');
      if (!node.hasAttribute(name)) return false;
      if (raw !== undefined && node.getAttribute(name) !== raw.replace(/^"|"$/g, '')) return false;
    }
  }
  return true;
}

/** Descendant selectors only ("nav[aria-label=Main] a"); one selector, no commas. */
function matches(node, selector) {
  const parts = selector.trim().split(/\s+/);
  if (!matchesPart(node, parts.at(-1))) return false;
  let i = parts.length - 2;
  for (let p = node.parent; p && i >= 0; p = p.parent) if (matchesPart(p, parts[i])) i--;
  return i < 0;
}

export class FakeElement extends FakeNode {
  constructor(document, tag, ns = null) {
    super();
    this.ownerDocument = document;
    this.tagName = tag.toUpperCase();
    this.namespaceURI = ns;
    this.childNodes = [];
    this.attrs = new Map();
    this.listeners = new Map();
    this.value = '';
    this.checked = false;
    const el = this;
    this.classList = {
      contains: (c) => el.className.split(/\s+/).includes(c),
      add: (c) => el.classList.toggle(c, true),
      remove: (c) => el.classList.toggle(c, false),
      toggle(c, force) {
        const has = this.contains(c);
        const on = force ?? !has;
        if (on && !has) el.className = `${el.className} ${c}`.trim();
        if (!on && has) el.className = el.className.split(/\s+/).filter((x) => x !== c).join(' ');
        return on;
      },
    };
  }
  get id() {
    return this.getAttribute('id') ?? '';
  }
  set id(v) {
    this.setAttribute('id', v);
  }
  get className() {
    return this.getAttribute('class') ?? '';
  }
  set className(v) {
    this.setAttribute('class', v);
  }
  get hidden() {
    return this.hasAttribute('hidden');
  }
  set hidden(v) {
    this.toggleAttribute('hidden', v);
  }
  get disabled() {
    return this.hasAttribute('disabled');
  }
  set disabled(v) {
    this.toggleAttribute('disabled', v);
  }
  get name() {
    return this.getAttribute('name') ?? '';
  }
  get type() {
    return this.getAttribute('type') ?? '';
  }
  get dataset() {
    const out = {};
    for (const [k, v] of this.attrs) {
      if (k.startsWith('data-')) out[k.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())] = v;
    }
    return out;
  }
  get children() {
    return this.childNodes.filter((n) => n instanceof FakeElement);
  }
  setAttribute(k, v) {
    this.attrs.set(k, String(v));
  }
  getAttribute(k) {
    return this.attrs.has(k) ? this.attrs.get(k) : null;
  }
  hasAttribute(k) {
    return this.attrs.has(k);
  }
  removeAttribute(k) {
    this.attrs.delete(k);
  }
  toggleAttribute(k, on) {
    if (on) this.attrs.set(k, '');
    else this.attrs.delete(k);
  }
  append(...nodes) {
    for (const n of nodes) {
      const node = n instanceof FakeNode ? n : new FakeText(n);
      node.parent?.childNodes.splice(node.parent.childNodes.indexOf(node), 1);
      node.parent = this;
      this.childNodes.push(node);
    }
  }
  replaceChildren(...nodes) {
    for (const n of this.childNodes) n.parent = null;
    this.childNodes = [];
    this.append(...nodes);
  }
  get textContent() {
    return this.childNodes.map((n) => n.textContent).join('');
  }
  set textContent(v) {
    this.replaceChildren(String(v));
  }
  contains(node) {
    for (let p = node; p; p = p.parent) if (p === this) return true;
    return false;
  }
  closest(selector) {
    for (let p = this; p instanceof FakeElement; p = p.parent) if (matches(p, selector)) return p;
    return null;
  }
  *descendants() {
    for (const c of this.children) {
      yield c;
      yield* c.descendants();
    }
  }
  querySelectorAll(selector) {
    return [...this.descendants()].filter((n) => matches(n, selector));
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] ?? null;
  }
  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }
  focus() {
    this.ownerDocument.activeElement = this;
  }
  reset() {
    for (const n of this.descendants()) {
      n.value = '';
      n.checked = false;
    }
  }
  /** Dispatches and bubbles; resolves when every (possibly async) listener has finished. */
  dispatch(type, init = {}) {
    const event = {
      type,
      target: this,
      defaultPrevented: false,
      stopped: false,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {
        this.stopped = true;
      },
      ...init,
    };
    const results = [];
    for (let p = this; p && !event.stopped; p = p.parent) {
      for (const fn of p.listeners.get(type) ?? []) results.push(fn(event));
    }
    return Promise.all(results);
  }
  click() {
    if (this.disabled) return Promise.resolve([]);
    return this.dispatch('click');
  }
}

class FakeDocument {
  constructor() {
    this.listeners = new Map();
    this.activeElement = null;
    this.title = '';
    this.documentElement = new FakeElement(this, 'html');
    this.body = new FakeElement(this, 'body');
    this.documentElement.append(this.body);
    // Events bubble from <html> to the document.
    this.documentElement.parent = this;
  }
  createElement(tag) {
    return new FakeElement(this, tag);
  }
  createElementNS(ns, tag) {
    return new FakeElement(this, tag, ns);
  }
  createTextNode(data) {
    return new FakeText(data);
  }
  getElementById(id) {
    return this.querySelector(`#${id}`);
  }
  querySelectorAll(selector) {
    return [this.documentElement, ...this.documentElement.descendants()].filter((n) => matches(n, selector));
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] ?? null;
  }
  addEventListener(type, fn) {
    FakeElement.prototype.addEventListener.call(this, type, fn);
  }
}

class FakeFormData {
  constructor(form) {
    this.entries = [];
    for (const n of form.descendants()) {
      if (!n.name || n.disabled) continue;
      if (n.type === 'checkbox' && !n.checked) continue;
      this.entries.push([n.name, n.value]);
    }
  }
  get(name) {
    return this.entries.find(([k]) => k === name)?.[1] ?? null;
  }
  getAll(name) {
    return this.entries.filter(([k]) => k === name).map(([, v]) => v);
  }
}

/** Builds a tree from [tag, attrs, ...children] arrays and plain strings. */
export function build(document, spec) {
  if (typeof spec === 'string') return document.createTextNode(spec);
  const [tag, attrs = {}, ...children] = spec;
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'value') node.value = v;
    node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.map((c) => build(document, c)));
  return node;
}

/** The catalogue as the site would fetch it. */
export async function catalogResponse() {
  const body = await readFile(join(ROOT, 'public/catalog/apps.json'), 'utf8');
  return { ok: true, json: async () => JSON.parse(body) };
}

/**
 * Installs the fake browser globals. `fetch` serves the catalogue and answers 404 for anything
 * else (so the Firebase config is never found and no SDK is loaded). Returns the document and
 * the media-query listeners so tests can fire them.
 */
export function installDom({ search = '', userAgent = '', brands = [], architecture = '', media = {} } = {}) {
  const document = new FakeDocument();
  const mediaListeners = [];
  const globals = {
    document,
    Node: FakeNode,
    FormData: FakeFormData,
    location: { search, hostname: 'getrusty.example' },
    navigator: {
      userAgent,
      platform: '',
      userAgentData: { brands, platform: '', getHighEntropyValues: async () => ({ architecture }) },
    },
    matchMedia: (query) => ({
      matches: Boolean(media[query]),
      addEventListener: (type, fn) => mediaListeners.push({ query, type, fn }),
    }),
    fetch: async (url) => (url === '/catalog/apps.json' ? catalogResponse() : { ok: false, status: 404 }),
  };
  for (const [k, v] of Object.entries(globals)) {
    Object.defineProperty(globalThis, k, { value: v, configurable: true, writable: true });
  }
  return { document, mediaListeners };
}

/** Waits until `check()` is truthy, letting pending promises and file reads run. */
export async function until(check, what = 'condition') {
  for (let i = 0; i < 200; i++) {
    if (check()) return;
    await new Promise((r) => setTimeout(r, 5));
  }
  throw new Error(`timed out waiting for ${what}`);
}
