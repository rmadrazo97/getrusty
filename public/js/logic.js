// Pure helpers for the site: no DOM, no network. Pages import them, and so do the Node tests
// (tests/site.test.mjs), so everything here must run in Node as well as in a browser.

export const PLATFORM_NAMES = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

export const STATUS_LABELS = { placeholder: 'Placeholder', requested: 'Requested', planned: 'Planned', beta: 'Beta', stable: 'Stable' };

/** Slugs that have their own Rusty-made icon at /brand/icons/<slug>.svg. */
export const ICON_SLUGS = ['maccy-alternative', 'explain-and-send-screenshots-alternative'];

export const FALLBACK_ICON = '/brand/icons/fallback.svg';

/** The icon path for a catalogue entry; slugs without their own drawing get the fallback. */
export function iconFor(slug) {
  return ICON_SLUGS.includes(slug) ? `/brand/icons/${slug}.svg` : FALLBACK_ICON;
}

/**
 * The visitor's OS and chip, from what the browser reports:
 * `userAgent` and `platform` (navigator), `uaPlatform` (navigator.userAgentData.platform) and
 * `architecture` (the high-entropy client hint, "arm" or "x86").
 * Phones and tablets count as no OS (there are no builds for them). On macOS the chip is known
 * only from the client hint: browsers report an Intel user agent on every Mac.
 */
export function detectPlatform({ userAgent = '', platform = '', uaPlatform = '', architecture = '' } = {}) {
  const ua = String(userAgent ?? '');
  const plat = String(platform ?? '');
  const hint = String(uaPlatform ?? '');
  const none = { os: null, arch: null };
  if (/iPhone|iPad|iPod|Android/i.test(ua) || /^(Android|iOS)$/i.test(hint) || /iPhone|iPad|iPod/i.test(plat)) return none;
  if (/CrOS/.test(ua) || /^Chrome OS$/i.test(hint)) return none;

  let os = null;
  if (/^macOS$/i.test(hint) || /^Mac/i.test(plat) || /Macintosh|Mac OS X/.test(ua)) os = 'macos';
  else if (/^Windows$/i.test(hint) || /^Win/i.test(plat) || /Windows/.test(ua)) os = 'windows';
  else if (/^Linux$/i.test(hint) || /Linux/i.test(plat) || /Linux|X11/.test(ua)) os = 'linux';
  if (!os) return none;

  let arch = null;
  const a = String(architecture ?? '').toLowerCase();
  if (a === 'arm') arch = 'arm64';
  else if (a === 'x86') arch = 'x86_64';
  else if (os !== 'macos') {
    const src = `${ua} ${plat}`;
    if (/aarch64|arm64|armv8/i.test(src)) arch = 'arm64';
    else if (/x86_64|x64|amd64|Win64|WOW64/i.test(src)) arch = 'x86_64';
  }
  return { os, arch };
}

function fileName(urlOrName) {
  return String(urlOrName ?? '').split(/[?#]/)[0].split('/').pop();
}

/** "arm64", "x86_64" or null, from a download's file name. */
export function downloadArch(download) {
  const file = fileName(download?.url).toLowerCase();
  if (/(arm64|aarch64|apple-silicon)/.test(file)) return 'arm64';
  if (/(x86_64|x64|amd64|intel)/.test(file)) return 'x86_64';
  return null;
}

/**
 * The builds to offer first for the visitor's { os, arch }. On macOS with a known chip, only the
 * matching build when there is one; otherwise every build for that OS. [] for no OS or no build.
 */
export function pickPrimaryDownloads(downloads, { os = null, arch = null } = {}) {
  if (!os || !Array.isArray(downloads)) return [];
  const builds = downloads.filter((d) => d?.platform === os);
  if (os === 'macos' && arch) {
    const match = builds.filter((d) => downloadArch(d) === arch);
    if (match.length) return match;
  }
  return builds;
}

const VERSION = /(?:^|-)v?(\d+\.\d+\.\d+(?:-(?:alpha|beta|rc|pre|dev)(?:\.?\d+)*)?)(?=$|[-_.])/i;

/** The first X.Y.Z (with an optional pre-release suffix) that is its own part of a file name. */
export function parseVersion(fileNameOrUrl) {
  const m = VERSION.exec(fileName(fileNameOrUrl));
  return m ? m[1] : null;
}

/** The version of the first download whose file name has one, else null. */
export function appVersion(app) {
  for (const d of app?.downloads ?? []) {
    const v = parseVersion(d?.url);
    if (v) return v;
  }
  return null;
}

/** Entries whose name or summary contains the query (case-insensitive), in the category if one is given. */
export function filterApps(apps, { query = '', category = '' } = {}) {
  const q = String(query ?? '').trim().toLowerCase();
  const cat = String(category ?? '').trim();
  return (apps ?? []).filter((a) => {
    if (cat && a.category !== cat) return false;
    if (!q) return true;
    return String(a.name ?? '').toLowerCase().includes(q) || String(a.summary ?? '').toLowerCase().includes(q);
  });
}

/** The catalogue's categories, unique, non-empty and sorted. */
export function categoriesOf(apps) {
  const set = new Set();
  for (const a of apps ?? []) if (typeof a.category === 'string' && a.category.trim()) set.add(a.category.trim());
  return [...set].sort((x, y) => x.localeCompare(y));
}

/** Discover's hero: the last `beta` entry in catalogue order, else null (no hero). */
export function pickHero(apps) {
  const betas = (apps ?? []).filter((a) => a?.status === 'beta');
  return betas.at(-1) ?? null;
}

/** A tile's tagline: the first sentence of the summary (up to the first . ! or ? followed by a space or the end). */
export function tagline(summary) {
  const text = String(summary ?? '').trim().replace(/\s+/g, ' ');
  const m = /^.*?[.!?](?=\s|$)/.exec(text);
  return m ? m[0] : text;
}

/** The pill on a Discover tile: "Get" for a beta, "View" for anything else. */
export function tilePill(app) {
  return app?.status === 'beta' ? 'Get' : 'View';
}

/** The visitor's platform as shown under Get: "macOS (Apple Silicon)", "Windows (x64)", or null when unknown. */
export function platformLabel({ os = null, arch = null } = {}) {
  if (!os) return null;
  const name = PLATFORM_NAMES[os] ?? os;
  if (!arch) return name;
  const chip = os === 'macos' ? (arch === 'arm64' ? 'Apple Silicon' : 'Intel') : arch === 'arm64' ? 'ARM64' : 'x64';
  return `${name} (${chip})`;
}

/**
 * The app page's stats row, all from the catalogue: exactly Status, Version, Platforms, Category,
 * Licence/Credit and Source. Each item is { label, value } plus `href` for a link.
 */
export function appStats(app) {
  const platforms = (app.platforms ?? []).map((p) => PLATFORM_NAMES[p] ?? p);
  const source = app.source ? { label: 'Source', value: 'GitHub', href: app.source } : { label: 'Source', value: 'Not published' };
  return [
    { label: 'Status', value: STATUS_LABELS[app.status] ?? String(app.status) },
    { label: 'Version', value: appVersion(app) ?? 'Not released' },
    { label: 'Platforms', value: platforms.length ? platforms.join(', ') : 'None yet' },
    { label: 'Category', value: app.category || 'None' },
    { label: 'Licence/Credit', value: app.credit ? `${app.credit.project} (${app.credit.license})` : 'Independent build' },
    source,
  ];
}

/** True when navigator.userAgentData.brands names Chromium. */
export function isChromium(brands) {
  return Array.isArray(brands) && brands.some((b) => /chromium/i.test(String(b?.brand ?? '')));
}

/** "1 app", "2 apps". */
export function countLabel(n) {
  return `${n} ${n === 1 ? 'app' : 'apps'}`;
}
