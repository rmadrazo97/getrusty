// The catalogue is a static file in the repo (public/catalog/apps.json), changed by pull request.

export async function loadCatalog() {
  const res = await fetch('/catalog/apps.json', { cache: 'no-cache' });
  if (!res.ok) throw new Error('Could not load the catalogue');
  const data = await res.json();
  return data.apps;
}

// Slugs an entry had before it was renamed, mapped to its slug now, so old app-page links still work.
export const RENAMED_SLUGS = {
  'maccy-alternative': 'patina',
  'explain-and-send-screenshots-alternative': 'rusty-shot',
};

/** The slug an app page should show: renamed slugs resolve to the new one. */
export function currentSlug(slug) {
  return Object.hasOwn(RENAMED_SLUGS, slug) ? RENAMED_SLUGS[slug] : slug;
}

export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === null || v === undefined || v === false) continue;
    if (k === 'class') node.className = v;
    else node.setAttribute(k, v === true ? '' : v);
  }
  for (const child of children.flat()) {
    if (child === null || child === undefined || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

export function statusTag(status) {
  const labels = { placeholder: 'Placeholder', requested: 'Requested', planned: 'Planned', beta: 'Beta', stable: 'Stable' };
  return el('span', { class: `tag ${status === 'placeholder' ? 'placeholder' : ''}` }, labels[status] ?? status);
}

/** "Based on the ideas of <project> (<license>)", linked; the other app's name only, never its logo. */
export function creditLine(app) {
  if (!app.credit) return null;
  return el(
    'p',
    { class: 'credit' },
    'Credit: inspired by ',
    el('a', { href: app.credit.url, rel: 'noopener' }, app.credit.project),
    ` (${app.credit.license} license). Independent project, not affiliated with ${app.credit.project}.`,
  );
}

const PLATFORM_NAMES = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

/** "Download for macOS (Apple Silicon)" etc.; the macOS chip is worked out from the asset file name. */
export function downloadLabel(d) {
  const platform = PLATFORM_NAMES[d.platform] ?? d.platform;
  const file = String(d.url ?? '').split('/').pop().toLowerCase();
  let arch = '';
  if (d.platform === 'macos') {
    if (/(arm64|aarch64|apple-silicon)/.test(file)) arch = ' (Apple Silicon)';
    else if (/(x86_64|x64|amd64|intel)/.test(file)) arch = ' (Intel)';
  }
  return `Download for ${platform}${arch}`;
}

function downloadLink(d) {
  const link = el('a', { class: 'btn primary', href: d.url, rel: 'noopener' });
  link.textContent = downloadLabel(d);
  return link;
}

export function appCard(app) {
  const download = app.downloads.length
    ? app.downloads.map(downloadLink)
    : el('button', { class: 'btn', disabled: true, title: 'Not built yet' }, 'No download yet');
  return el(
    'article',
    { class: 'card' },
    el('div', {}, statusTag(app.status), app.category ? el('span', { class: 'tag' }, app.category) : null),
    el('h3', {}, app.name),
    el('p', {}, app.summary),
    creditLine(app),
    el(
      'div',
      { class: 'actions' },
      download,
      el('a', { class: 'btn', href: `/app.html?app=${encodeURIComponent(app.slug)}` }, 'Report a bug or request a feature'),
    ),
  );
}
