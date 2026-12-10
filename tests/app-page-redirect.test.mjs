// public/js/app-page.js opened at an old slug: it sends the visitor to the new one with
// location.replace and renders nothing.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { installDom } from './helpers/fake-dom.mjs';
import { appPageDom } from './helpers/app-page-dom.mjs';

const { document } = installDom({ search: '?app=maccy-alternative' });
const replaced = [];
location.replace = (url) => replaced.push(url);
appPageDom(document);
await import('../public/js/app-page.js');
await new Promise((r) => setTimeout(r, 20));

test('?app=maccy-alternative goes to ?app=patina through location.replace', () => {
  assert.deepEqual(replaced, ['/app.html?app=patina']);
  assert.equal(document.getElementById('app-head').textContent, '');
});
