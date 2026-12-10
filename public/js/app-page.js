// One catalogue entry: bug reports and feature requests, stored in Firestore `reports/{id}`
// with kind "bug" or "feature". A scheduled job forwards each one to the factory's tracker.
import { backend, clean, LIMITS, visitorId } from './backend.js';
import { appIcon, creditLine, downloadLabel, el, loadCatalog, statusTag } from './catalog.js';
import { appStats, detectPlatform, downloadArch, pickPrimaryDownloads, platformLabel } from './logic.js';
import { redirectFor } from './redirects.js';

const slug = new URLSearchParams(location.search).get('app') ?? '';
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

/** What the browser says about the visitor's OS and chip; the chip hint needs a promise. */
async function visitorPlatform() {
  const info = {
    userAgent: navigator.userAgent,
    platform: navigator.platform,
    uaPlatform: navigator.userAgentData?.platform ?? '',
    architecture: '',
  };
  try {
    const hints = await navigator.userAgentData?.getHighEntropyValues?.(['architecture']);
    info.architecture = hints?.architecture ?? '';
  } catch {
    // No hint: the chip stays unknown and both macOS builds are offered.
  }
  return detectPlatform(info);
}

/** The line under Get: the platform the browser reported, or that it reported none. */
function detectedLine(platform) {
  const label = platformLabel(platform);
  return el('p', { class: 'detected' }, label ? `Detected: ${label}` : 'Platform not detected');
}

/** The Get button(s), the detected platform under them, and the Other platforms menu, which lists every download. */
function getControls(app, platform) {
  if (!app.downloads.length) {
    return el('div', { class: 'get' }, el('div', { class: 'get-lead' }, el('button', { class: 'btn get-btn', type: 'button', disabled: true }, 'No download yet')));
  }
  const menuId = 'other-platforms';
  const menu = el(
    'ul',
    { id: menuId, class: 'menu glass small', hidden: true },
    ...app.downloads.map((d) => el('li', {}, el('a', { href: d.url, rel: 'noopener' }, downloadLabel(d)))),
  );
  const toggles = [];
  let opener = null;
  const setOpen = (open, from) => {
    menu.hidden = !open;
    for (const t of toggles) t.setAttribute('aria-expanded', String(open));
    if (open) opener = from;
  };
  const toggle = (label, cls) => {
    const b = el('button', { class: cls, type: 'button', 'aria-expanded': 'false', 'aria-controls': menuId }, label);
    b.addEventListener('click', () => setOpen(menu.hidden, b));
    toggles.push(b);
    return b;
  };

  const primary = pickPrimaryDownloads(app.downloads, platform);
  let lead;
  if (primary.length === 1) {
    lead = [el('a', { class: 'btn primary get-btn', href: primary[0].url, rel: 'noopener', 'aria-label': downloadLabel(primary[0]) }, 'Get')];
  } else if (primary.length > 1) {
    lead = primary.map((d) => {
      const arch = downloadArch(d);
      const text = d.platform === 'macos' && arch ? `Get for ${arch === 'arm64' ? 'Apple Silicon' : 'Intel'}` : downloadLabel(d);
      return el('a', { class: 'btn primary get-btn', href: d.url, rel: 'noopener', 'aria-label': downloadLabel(d) }, text);
    });
  } else {
    lead = [toggle('Get', 'btn primary get-btn')];
  }
  const other = toggle('Other platforms', 'btn small');
  const wrap = el(
    'div',
    { class: 'get' },
    el('div', { class: 'get-lead' }, el('div', { class: 'get-buttons' }, ...lead), detectedLine(platform)),
    el('div', { class: 'menu-wrap' }, other, menu),
  );
  wrap.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || menu.hidden) return;
    event.stopPropagation();
    setOpen(false);
    (opener ?? other).focus();
  });
  menu.addEventListener('click', (event) => {
    if (event.target.closest('a')) setOpen(false);
  });
  document.addEventListener('click', (event) => {
    if (!menu.hidden && !wrap.contains(event.target)) setOpen(false);
  });
  return wrap;
}

function statsList(app) {
  return el(
    'dl',
    { class: 'stats' },
    ...appStats(app).map((s) =>
      el('div', { class: 'stat' }, el('dt', {}, s.label), el('dd', {}, s.href ? el('a', { href: s.href, rel: 'noopener' }, s.value) : s.value)),
    ),
  );
}

async function main() {
  const [apps, platform] = await Promise.all([loadCatalog(), visitorPlatform()]);
  const app = apps.find((a) => a.slug === slug);
  if (!app) {
    head.replaceChildren(
      el('section', { class: 'head-panel no-icon glass large' }, el('div', { class: 'head-text' }, el('h1', {}, 'App not found'), el('p', { class: 'lede' }, el('a', { href: '/' }, 'Back to Discover')))),
    );
    document.getElementById('feedback').hidden = true;
    document.getElementById('reports-section').hidden = true;
    return;
  }
  document.title = `${app.name} · Rusty`;
  head.replaceChildren(
    el(
      'section',
      { class: 'head-panel glass large', 'aria-labelledby': 'app-title' },
      appIcon(app, 128, { glow: true }),
      el(
        'div',
        { class: 'head-text' },
        el('h1', { id: 'app-title' }, app.name),
        el('div', { class: 'tags' }, statusTag(app.status)),
        getControls(app, platform),
      ),
    ),
    el('section', { class: 'panel glass', 'aria-label': 'Details' }, statsList(app)),
    el('section', { class: 'panel glass', 'aria-labelledby': 'about-title' }, el('h2', { id: 'about-title' }, 'About'), el('p', { class: 'description' }, app.summary), creditLine(app)),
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

const moved = redirectFor(slug);
if (moved) location.replace(moved);
else main().catch((e) => head.replaceChildren(el('p', { class: 'notice error' }, e.message)));
