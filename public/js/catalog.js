// The catalogue is a static file in the repo (public/catalog/apps.json), changed by pull request.
import { downloadArch, iconFor, PLATFORM_NAMES, STATUS_LABELS, tagline, tilePill } from './logic.js';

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

/** Rusty's own icon for an entry, at a fixed size so nothing shifts while it loads. `glow` adds the rust glow. */
export function appIcon(app, size, { glow = false } = {}) {
  return el('img', { class: `app-icon${glow ? ' glow' : ''}`, src: iconFor(app.slug), alt: '', width: size, height: size, decoding: 'async' });
}

export function appHref(app) {
  return `/app.html?app=${encodeURIComponent(app.slug)}`;
}

/**
 * One tile of the Discover grid: icon, name, tagline, category, status and a Get/View pill.
 * The whole tile is clickable through its heading link; the pill only shows what the link does.
 */
export function appTile(app) {
  const pill = tilePill(app);
  return el(
    'article',
    { class: 'tile glass' },
    el('div', { class: 'tile-top' }, appIcon(app, 64), el('span', { class: `pill${pill === 'Get' ? ' get' : ''}`, 'aria-hidden': 'true' }, pill)),
    el(
      'div',
      { class: 'tile-body' },
      el('h3', {}, el('a', { class: 'stretched', href: appHref(app), 'aria-label': `${app.name}: ${pill}` }, app.name)),
      el('p', { class: 'tagline' }, tagline(app.summary)),
    ),
    el('div', { class: 'tags' }, app.category ? el('span', { class: 'tag category' }, app.category) : null, statusTag(app.status)),
  );
}

/** Discover's hero: a large blurred icon as art, the glowing icon, a badge, name, tagline and Get. */
export function heroCard(app) {
  return el(
    'article',
    { class: 'hero-card' },
    el('img', { class: 'hero-art', src: iconFor(app.slug), alt: '', width: 512, height: 512, decoding: 'async', 'aria-hidden': 'true' }),
    appIcon(app, 128, { glow: true }),
    el(
      'div',
      { class: 'hero-body' },
      el('p', { class: 'eyebrow' }, 'Featured'),
      el('h2', {}, app.name),
      el('p', { class: 'tagline' }, tagline(app.summary)),
      el(
        'div',
        { class: 'actions' },
        el('a', { class: 'btn primary get-btn', href: appHref(app), 'aria-label': `Get ${app.name}` }, 'Get'),
        el('span', { class: 'badge' }, statusTag(app.status)),
      ),
    ),
  );
}
