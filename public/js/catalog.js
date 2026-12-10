// The catalogue is a static file in the repo (public/catalog/apps.json), changed by pull request.
import { downloadArch, iconFor, PLATFORM_NAMES, STATUS_LABELS } from './logic.js';

export async function loadCatalog() {
  const res = await fetch('/catalog/apps.json', { cache: 'no-cache' });
  if (!res.ok) throw new Error('Could not load the catalogue');
  const data = await res.json();
  return data.apps;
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
  return el('span', { class: `tag${status === 'placeholder' ? ' placeholder' : ''}` }, STATUS_LABELS[status] ?? status);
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

/** "Download for macOS (Apple Silicon)" etc.; the macOS chip is worked out from the asset file name. */
export function downloadLabel(d) {
  const platform = PLATFORM_NAMES[d.platform] ?? d.platform;
  let arch = '';
  if (d.platform === 'macos') {
    const a = downloadArch(d);
    if (a === 'arm64') arch = ' (Apple Silicon)';
    else if (a === 'x86_64') arch = ' (Intel)';
  }
  return `Download for ${platform}${arch}`;
}

/** Rusty's own icon for an entry, at a fixed size so nothing shifts while it loads. */
export function appIcon(app, size) {
  return el('img', { class: 'app-icon', src: iconFor(app.slug), alt: '', width: size, height: size, decoding: 'async' });
}

export function appHref(app) {
  return `/app.html?app=${encodeURIComponent(app.slug)}`;
}

/** One tile of the Discover grid; the whole tile is clickable through its heading link. */
export function appTile(app) {
  return el(
    'article',
    { class: 'tile glass' },
    appIcon(app, 56),
    el(
      'div',
      { class: 'tile-body' },
      el('h3', {}, el('a', { class: 'stretched', href: appHref(app) }, app.name)),
      el('p', { class: 'alt' }, `Alternative to ${app.alternativeTo}`),
      el('div', { class: 'tags' }, statusTag(app.status), app.category ? el('span', { class: 'tag category' }, app.category) : null),
    ),
  );
}

/** The large card at the top of Discover. */
export function featuredCard(app) {
  return el(
    'article',
    { class: 'featured-card' },
    appIcon(app, 96),
    el(
      'div',
      { class: 'featured-body' },
      el('p', { class: 'eyebrow' }, 'Featured'),
      el('h2', {}, app.name),
      el('p', { class: 'alt' }, `Alternative to ${app.alternativeTo}`),
      el('p', { class: 'summary' }, app.summary),
      el(
        'div',
        { class: 'actions' },
        statusTag(app.status),
        el('a', { class: 'btn primary', href: appHref(app), 'aria-label': `View ${app.name}` }, 'View'),
      ),
    ),
  );
}
