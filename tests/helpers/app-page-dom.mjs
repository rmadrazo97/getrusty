// The app page's markup (public/app.html, trimmed to what app-page.js reads) on the fake DOM.
import { build } from './fake-dom.mjs';

export function appPageDom(document) {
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
}

/** Serves the Hosting config as well as the catalogue, so backend.js loads the (fake) SDK. */
export async function hostingFetch(url) {
  const { catalogResponse } = await import('./fake-dom.mjs');
  return url === '/__/firebase/init.json' ? { ok: true, json: async () => ({ projectId: 'demo-getrusty' }) } : catalogResponse();
}
