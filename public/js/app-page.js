// One catalogue entry: bug reports and feature requests, stored in Firestore `reports/{id}`
// with kind "bug" or "feature". A scheduled job forwards each one to the factory's tracker.
import { backend, clean, LIMITS, visitorId } from './backend.js';
import { creditLine, currentSlug, el, loadCatalog, statusTag } from './catalog.js';

const requested = new URLSearchParams(location.search).get('app') ?? '';
const slug = currentSlug(requested);
// An old link to a renamed app: move the address to the new slug.
if (slug !== requested) history.replaceState(null, '', `/app.html?app=${encodeURIComponent(slug)}`);
const head = document.getElementById('app-head');
const form = document.getElementById('report-form');
const notice = document.getElementById('report-notice');
const list = document.getElementById('reports');
const tabs = document.querySelectorAll('[data-kind]');
let kind = 'bug';

function show(msg, error = false) {
  notice.textContent = msg;
  notice.className = `notice${error ? ' error' : ''}`;
  notice.hidden = false;
}

function setKind(next) {
  kind = next;
  for (const t of tabs) t.setAttribute('aria-selected', String(t.dataset.kind === kind));
  for (const f of form.querySelectorAll('[data-only]')) f.hidden = f.dataset.only !== kind;
  form.querySelector('button[type=submit]').textContent = kind === 'bug' ? 'Send bug report' : 'Send feature request';
}

async function renderReports() {
  try {
    await loadReports();
  } catch (e) {
    list.replaceChildren(el('p', { class: 'notice error' }, `Could not load reports: ${e.message}`));
  }
}

async function loadReports() {
  const { fs, db } = await backend();
  const q = fs.query(fs.collection(db, 'reports'), fs.where('app', '==', slug), fs.orderBy('createdAt', 'desc'), fs.limit(50));
  const snap = await fs.getDocs(q);
  if (snap.empty) {
    list.replaceChildren(el('p', { class: 'empty' }, 'Nothing reported yet.'));
    return;
  }
  list.replaceChildren(
    ...snap.docs.map((d) => {
      const r = d.data();
      return el(
        'div',
        { class: 'row' },
        el(
          'div',
          { class: 'body' },
          el('span', { class: 'tag' }, r.kind === 'bug' ? 'Bug' : 'Feature'),
          el('h3', {}, r.title),
          el('p', {}, r.details),
        ),
      );
    }),
  );
}

async function main() {
  const apps = await loadCatalog();
  const app = apps.find((a) => a.slug === slug);
  if (!app) {
    head.replaceChildren(el('h1', {}, 'App not found'), el('p', { class: 'lede' }, el('a', { href: '/' }, 'Back to the catalogue')));
    form.hidden = true;
    document.getElementById('reports-section').hidden = true;
    return;
  }
  document.title = `${app.name} · Rusty`;
  head.replaceChildren(
    el('div', {}, statusTag(app.status)),
    el('h1', {}, app.name),
    el('p', { class: 'lede' }, app.summary),
    creditLine(app),
  );
  for (const t of tabs) t.addEventListener('click', () => setKind(t.dataset.kind));
  setKind('bug');
  await renderReports();
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  const data = new FormData(form);
  const title = clean(data.get('title'), LIMITS.title);
  const details = clean(data.get('details'), LIMITS.details);
  if (title.length < 5 || details.length < 10) {
    show('Give a short title and a few words of detail.', true);
    return;
  }
  const doc = { app: slug, kind, title, details, createdAt: null };
  if (kind === 'bug') {
    doc.version = clean(data.get('version'), LIMITS.version);
    doc.os = clean(data.get('os'), LIMITS.os);
  }
  const submit = form.querySelector('button[type=submit]');
  submit.disabled = true;
  try {
    const { fs, db } = await backend();
    await visitorId();
    doc.createdAt = fs.serverTimestamp();
    await fs.addDoc(fs.collection(db, 'reports'), doc);
  } catch (e) {
    show(`Could not send it: ${e.message}`, true);
    submit.disabled = false;
    return;
  }
  form.reset();
  submit.disabled = false;
  show('Thanks. It is on its way to the factory that maintains this app.');
  await renderReports();
});

main().catch((e) => head.replaceChildren(el('p', { class: 'notice error' }, e.message)));
