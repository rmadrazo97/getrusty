// public/js/app-page.js opened at the old screenshot slug: it goes to rusty-shot with location.replace.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { installDom } from './helpers/fake-dom.mjs';
import { appPageDom } from './helpers/app-page-dom.mjs';

const { document } = installDom({ search: '?app=explain-and-send-screenshots-alternative' });
const replaced = [];
location.replace = (url) => replaced.push(url);
appPageDom(document);
await import('../public/js/app-page.js');
await new Promise((r) => setTimeout(r, 20));

test('?app=explain-and-send-screenshots-alternative goes to ?app=rusty-shot through location.replace', () => {
  assert.deepEqual(replaced, ['/app.html?app=rusty-shot']);
  assert.equal(document.getElementById('app-head').textContent, '');
});
