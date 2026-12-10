import assert from 'node:assert/strict';
import { readdir, readFile, stat } from 'node:fs/promises';
import { extname, join, relative } from 'node:path';
import { test } from 'node:test';
import { ROOT } from '../scripts/guardrails.mjs';
import {
  appStats,
  appVersion,
  categoriesOf,
  detectPlatform,
  downloadArch,
  filterApps,
  FALLBACK_ICON,
  ICON_SLUGS,
  iconFor,
  isChromium,
  parseVersion,
  pickHero,
  pickPrimaryDownloads,
  platformLabel,
  tagline,
  tilePill,
} from '../public/js/logic.js';

const read = (rel) => readFile(join(ROOT, rel), 'utf8');
const catalog = JSON.parse(await read('public/catalog/apps.json'));
const apps = catalog.apps;
const patina = apps.find((a) => a.slug === 'patina');
const shots = apps.find((a) => a.slug === 'rusty-shot');
// A placeholder entry, as a fixture: the live catalogue lists only real apps.
const notes = {
  slug: 'example-notes',
  name: 'Example: Notes',
  status: 'placeholder',
  summary: 'Placeholder entry showing how a listing will look.',
  category: 'Productivity',
  platforms: [],
  downloads: [],
  source: null,
  credit: null,
};

const PAGES = ['public/index.html', 'public/app.html', 'public/requests.html', 'public/about.html', 'public/404.html'];
const BANNER = 'Early betas: Patina and Rusty Shot are free, unsigned test builds. Bugs are expected, so please report them.';
const FOOTER = 'Rusty makes light, fast desktop apps built in Rust. Each one is an original Rusty app with its own name.';

const MAC_UA = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const WIN_UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const LINUX_UA = 'Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0';
const ANDROID_UA = 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36';
const IPHONE_UA = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1';

// Shell

for (const page of PAGES) {
  test(`${page} uses the glass sidebar shell`, async () => {
    const html = await read(page);
    assert.match(html, /<aside class="sidebar glass large" id="sidebar">/);
    assert.match(html, /<nav aria-label="Main">/);
    const button = html.match(/<button class="menu-btn"[^>]*>/)?.[0];
    assert.ok(button, 'menu button');
    assert.match(button, /aria-label="Open menu"/);
    assert.match(button, /aria-expanded="false"/);
    assert.match(button, /aria-controls="site-menu"/);
    assert.match(html, /id="site-menu"/);
    assert.match(html, /<script type="module" src="\/js\/shell\.js"><\/script>/);
    assert.match(html, /<link rel="stylesheet" href="\/css\/styles\.css">/);
    assert.match(html, /<meta name="viewport" content="width=device-width, initial-scale=1">/);
    assert.match(html, /<link rel="icon" href="\/favicon\.svg"/);
    assert.ok(html.includes(`<div class="banner">${BANNER}</div>`), 'banner');
    assert.ok(html.includes(FOOTER), 'footer');
    assert.doesNotMatch(html, /\balternatives?\b|trademark|affiliated/i, 'no alternative framing or disclaimer');
    assert.match(html, /<a class="skip-link" href="#main">/);
    assert.match(html, /<main id="main"/);
    for (const label of ['Discover', 'Requests', 'How it works']) assert.ok(html.includes(`</span>${label}</a>`), label);
    // At most one current item, and only links inside the site (the 404 page is served at any depth).
    assert.ok((html.match(/aria-current="page"/g) ?? []).length <= 1);
    for (const [, href] of html.matchAll(/(?:href|src)="([^"]+)"/g)) assert.ok(href.startsWith('/') || href.startsWith('#'), href);
  });

  test(`${page} lists exactly the catalogue's categories in the sidebar`, async () => {
    const html = await read(page);
    const links = [...html.matchAll(/href="\/\?category=([^"]+)"/g)].map((m) => decodeURIComponent(m[1]));
    assert.deepEqual(links, categoriesOf(apps));
  });
}

test('no page or script says "Proof of concept, not launched" or mentions placeholder examples', async () => {
  for (const path of await files(join(ROOT, 'public'))) {
    const rel = relative(ROOT, path).split('\\').join('/');
    if (!['.html', '.js', '.json'].includes(extname(path))) continue;
    const text = await readFile(path, 'utf8');
    assert.doesNotMatch(text, /Proof of concept, not launched/i, rel);
    assert.doesNotMatch(text, /placeholder examples?|example placeholders?|other entries are placeholder/i, rel);
  }
});

test('the current page is marked in the sidebar', async () => {
  assert.match(await read('public/index.html'), /<a class="nav-item" href="\/" aria-current="page">/);
  assert.match(await read('public/requests.html'), /href="\/requests\.html" aria-current="page"/);
  assert.match(await read('public/about.html'), /href="\/about\.html" aria-current="page"/);
});

test('only Discover has the search field', async () => {
  for (const page of PAGES) {
    const has = (await read(page)).includes('id="search"');
    assert.equal(has, page === 'public/index.html', page);
  }
});

// Artwork

async function files(dir) {
  const out = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...(await files(path)));
    else out.push(path);
  }
  return out;
}

test('the wallpaper and icons are Rusty-made SVG files under public/brand/', async () => {
  await stat(join(ROOT, 'public/brand/wallpaper.svg'));
  await stat(join(ROOT, 'public/brand/icons/fallback.svg'));
  for (const slug of ICON_SLUGS) await stat(join(ROOT, `public/brand/icons/${slug}.svg`));
  for (const path of await files(join(ROOT, 'public/brand'))) {
    const rel = relative(ROOT, path);
    assert.equal(extname(path), '.svg', rel);
    const svg = await readFile(path, 'utf8');
    assert.doesNotMatch(svg, /<image/i, rel);
    assert.doesNotMatch(svg, /href\s*=\s*["']https?:/i, rel);
    assert.doesNotMatch(svg, /data:image/i, rel);
  }
  const wallpaper = await read('public/brand/wallpaper.svg');
  assert.match(wallpaper, /<feTurbulence/);
  assert.match(wallpaper, /<feColorMatrix/);
});

test('iconFor picks the icon by slug, with a fallback', () => {
  assert.equal(iconFor('patina'), '/brand/icons/patina.svg');
  assert.equal(iconFor('rusty-shot'), '/brand/icons/rusty-shot.svg');
  assert.equal(iconFor('maccy-alternative'), FALLBACK_ICON);
  assert.equal(iconFor('explain-and-send-screenshots-alternative'), FALLBACK_ICON);
  assert.equal(iconFor('example-notes'), FALLBACK_ICON);
  assert.equal(iconFor('no-such-app'), '/brand/icons/fallback.svg');
  assert.equal(iconFor(undefined), FALLBACK_ICON);
});

test('the icons are named after the apps and the old icon files are gone', async () => {
  assert.deepEqual(ICON_SLUGS, ['patina', 'rusty-shot']);
  for (const slug of ['maccy-alternative', 'explain-and-send-screenshots-alternative']) {
    await assert.rejects(stat(join(ROOT, `public/brand/icons/${slug}.svg`)), { code: 'ENOENT' }, slug);
  }
});

// Original apps, no other apps' names

test('the hero says Rusty makes light, fast desktop apps built in Rust', async () => {
  const html = await read('public/index.html');
  const lede = html.match(/<p class="lede">([^<]*)<\/p>/)?.[1] ?? '';
  assert.match(lede, /^Rusty makes light, fast desktop apps built in Rust\./);
});

test('no file under public/ names the old apps, except the redirect map', async () => {
  const OLD = /maccy|explain[\s-]+and[\s-]+send/i;
  for (const path of await files(join(ROOT, 'public'))) {
    const rel = relative(ROOT, path).split('\\').join('/');
    if (rel === 'public/js/redirects.js') continue;
    const text = await readFile(path, 'utf8');
    assert.doesNotMatch(text, OLD, rel);
  }
});

// OS and chip

test('detectPlatform reads the OS and, on macOS, the chip only from the client hint', () => {
  assert.deepEqual(detectPlatform({ userAgent: MAC_UA, platform: 'MacIntel', uaPlatform: 'macOS', architecture: 'arm' }), { os: 'macos', arch: 'arm64' });
  assert.deepEqual(detectPlatform({ userAgent: MAC_UA, platform: 'MacIntel', uaPlatform: 'macOS', architecture: 'x86' }), { os: 'macos', arch: 'x86_64' });
  assert.deepEqual(detectPlatform({ userAgent: MAC_UA, platform: 'MacIntel' }), { os: 'macos', arch: null });
  assert.deepEqual(detectPlatform({ userAgent: WIN_UA, platform: 'Win32', uaPlatform: 'Windows' }), { os: 'windows', arch: 'x86_64' });
  assert.deepEqual(detectPlatform({ userAgent: LINUX_UA, platform: 'Linux x86_64' }), { os: 'linux', arch: 'x86_64' });
  assert.deepEqual(detectPlatform({ userAgent: ANDROID_UA, platform: 'Linux armv81', uaPlatform: 'Android' }), { os: null, arch: null });
  assert.deepEqual(detectPlatform({ userAgent: ANDROID_UA, platform: 'Linux armv81' }), { os: null, arch: null });
  assert.deepEqual(detectPlatform({ userAgent: IPHONE_UA, platform: 'iPhone' }), { os: null, arch: null });
  assert.deepEqual(detectPlatform({}), { os: null, arch: null });
  assert.deepEqual(detectPlatform(), { os: null, arch: null });
});

test('downloadArch reads the chip from the file name', () => {
  assert.deepEqual(patina.downloads.map(downloadArch), ['arm64', 'x86_64', 'x86_64', 'x86_64']);
  assert.equal(downloadArch(shots.downloads[0]), 'arm64');
  assert.equal(downloadArch({ platform: 'linux', url: 'https://github.com/o/r/releases/download/v1/app.tar.gz' }), null);
});

test('pickPrimaryDownloads offers the build for the visitor, or both macOS builds when the chip is unknown', () => {
  const [macArm, macIntel, win, linux] = patina.downloads;
  assert.deepEqual(pickPrimaryDownloads(patina.downloads, { os: 'macos', arch: 'arm64' }), [macArm]);
  assert.deepEqual(pickPrimaryDownloads(patina.downloads, { os: 'macos', arch: 'x86_64' }), [macIntel]);
  assert.deepEqual(pickPrimaryDownloads(patina.downloads, { os: 'macos', arch: null }), [macArm, macIntel]);
  assert.deepEqual(pickPrimaryDownloads(patina.downloads, { os: 'windows', arch: 'x86_64' }), [win]);
  assert.deepEqual(pickPrimaryDownloads(patina.downloads, { os: 'linux', arch: null }), [linux]);
  assert.deepEqual(pickPrimaryDownloads(patina.downloads, { os: null, arch: null }), []);
  assert.deepEqual(pickPrimaryDownloads(notes.downloads, { os: 'macos', arch: 'arm64' }), []);
  assert.deepEqual(pickPrimaryDownloads([win], { os: 'macos', arch: 'arm64' }), []);
});

// Version

test('parseVersion reads X.Y.Z from release file names', () => {
  for (const d of patina.downloads) assert.equal(parseVersion(d.url), '0.2.0', d.url);
  for (const d of shots.downloads) assert.equal(parseVersion(d.url), '0.2.0', d.url);
  assert.equal(appVersion(shots), '0.2.0');
  assert.equal(parseVersion('app-1.2.0-beta.1-macos-arm64.zip'), '1.2.0-beta.1');
  assert.equal(parseVersion('app-v2.10.3-linux-x86_64.tar.gz'), '2.10.3');
  assert.equal(parseVersion('app-macos-arm64.zip'), null);
  assert.equal(parseVersion('app1.2.3.zip'), null);
  assert.equal(parseVersion(''), null);
  assert.equal(appVersion(patina), '0.2.0');
  assert.equal(appVersion(notes), null);
});

// Search and categories

test('filterApps matches name or summary, ignoring case and spaces, and filters by category', () => {
  const slugs = (list) => list.map((a) => a.slug);
  assert.deepEqual(slugs(filterApps(apps, { query: 'Patina' })), ['patina']);
  assert.deepEqual(slugs(filterApps(apps, { query: 'highlighter' })), ['rusty-shot']);
  assert.deepEqual(slugs(filterApps(apps, { query: '  CLIPBOARD  ' })), ['patina']);
  assert.deepEqual(slugs(filterApps(apps, { query: '' })), slugs(apps));
  assert.deepEqual(slugs(filterApps(apps, {})), slugs(apps));
  assert.deepEqual(slugs(filterApps(apps, { category: 'Productivity' })), []);
  assert.deepEqual(slugs(filterApps([...apps, notes], { category: 'Productivity' })), ['example-notes']);
  assert.deepEqual(slugs(filterApps(apps, { category: 'Utilities', query: 'screenshot' })), ['rusty-shot']);
  assert.deepEqual(filterApps(apps, { category: 'Games' }), []);
  assert.deepEqual(filterApps(apps, { query: 'nothing matches this' }), []);
});

test('categoriesOf lists unique, non-empty, sorted categories', () => {
  assert.deepEqual(categoriesOf(apps), ['Utilities']);
  assert.deepEqual(categoriesOf([...apps, notes]), ['Productivity', 'Utilities']);
  assert.deepEqual(categoriesOf([{ category: 'B' }, { category: '' }, { category: 'A' }, { category: 'B' }, {}]), ['A', 'B']);
});

// Discover hero and tiles. Fixtures only: nothing here depends on the real catalogue's slugs.

const entry = (slug, status, summary = `${slug} summary.`) => ({ slug, name: slug, status, summary, category: 'Utilities', downloads: [] });

test('pickHero picks the last beta entry in catalogue order', () => {
  const list = [entry('a', 'beta'), entry('b', 'placeholder'), entry('c', 'beta'), entry('d', 'stable'), entry('e', 'planned')];
  assert.equal(pickHero(list).slug, 'c');
  assert.equal(pickHero([entry('x', 'beta')]).slug, 'x');
  assert.equal(pickHero([entry('x', 'beta'), entry('y', 'beta')]).slug, 'y');
});

test('pickHero gives no hero when there is no beta entry', () => {
  assert.equal(pickHero([entry('a', 'placeholder'), entry('b', 'stable'), entry('c', 'requested')]), null);
  assert.equal(pickHero([]), null);
  assert.equal(pickHero(undefined), null);
});

test('tagline is the first sentence of the summary', () => {
  assert.equal(tagline('A small clipboard manager. It keeps history. v0.1.0 for macOS.'), 'A small clipboard manager.');
  assert.equal(tagline('Fast! Really fast.'), 'Fast!');
  assert.equal(tagline('Is it light? Yes.'), 'Is it light?');
  assert.equal(tagline('Version 0.1.0 is out. More soon.'), 'Version 0.1.0 is out.');
  assert.equal(tagline('  No full stop at all  '), 'No full stop at all');
  assert.equal(tagline('One line\n  over two.  Next.'), 'One line over two.');
  assert.equal(tagline(''), '');
  assert.equal(tagline(undefined), '');
  for (const a of apps) assert.ok(a.summary.startsWith(tagline(a.summary)), a.slug);
});

test('tilePill says Get for betas and View for everything else', () => {
  assert.equal(tilePill(entry('a', 'beta')), 'Get');
  for (const status of ['stable', 'placeholder', 'requested', 'planned']) assert.equal(tilePill(entry('a', status)), 'View', status);
});

test('platformLabel names the detected platform for the line under Get', () => {
  assert.equal(platformLabel({ os: 'macos', arch: 'arm64' }), 'macOS (Apple Silicon)');
  assert.equal(platformLabel({ os: 'macos', arch: 'x86_64' }), 'macOS (Intel)');
  assert.equal(platformLabel({ os: 'macos', arch: null }), 'macOS');
  assert.equal(platformLabel({ os: 'windows', arch: 'x86_64' }), 'Windows (x64)');
  assert.equal(platformLabel({ os: 'linux', arch: 'arm64' }), 'Linux (ARM64)');
  assert.equal(platformLabel({ os: null, arch: null }), null);
  assert.equal(platformLabel(), null);
});

test('no page or script renders the catalogue alternativeTo field', async () => {
  for (const rel of ['public/js/catalog.js', 'public/js/home.js', 'public/js/app-page.js', 'public/js/logic.js', 'public/index.html', 'public/app.html']) {
    assert.doesNotMatch(await read(rel), /alternativeTo|Alternative to \$\{/, rel);
  }
});

// App page stats

test('appStats shows exactly the six catalogue-derived stats', () => {
  assert.deepEqual(appStats(patina), [
    { label: 'Status', value: 'Beta' },
    { label: 'Version', value: '0.2.0' },
    { label: 'Platforms', value: 'macOS, Windows, Linux' },
    { label: 'Category', value: 'Utilities' },
    { label: 'Licence/Credit', value: 'Independent build' },
    { label: 'Source', value: 'GitHub', href: patina.source },
  ]);
  assert.deepEqual(appStats(shots)[4], { label: 'Licence/Credit', value: 'Independent build' });
  assert.deepEqual(appStats(notes), [
    { label: 'Status', value: 'Placeholder' },
    { label: 'Version', value: 'Not released' },
    { label: 'Platforms', value: 'None yet' },
    { label: 'Category', value: 'Productivity' },
    { label: 'Licence/Credit', value: 'Independent build' },
    { label: 'Source', value: 'Not published' },
  ]);
});

test('the app page shows no ratings, reviews or invented numbers', async () => {
  for (const rel of ['public/app.html', 'public/js/app-page.js', 'public/js/logic.js', 'public/index.html', 'public/js/home.js', 'public/js/catalog.js']) {
    assert.doesNotMatch(await read(rel), /\b(ratings?|reviews?|stars?)\b|downloads? count/i, rel);
  }
});

test('isChromium looks for the Chromium brand', () => {
  assert.equal(isChromium([{ brand: 'Chromium', version: '131' }, { brand: 'Google Chrome', version: '131' }]), true);
  assert.equal(isChromium([{ brand: 'Not_A Brand', version: '24' }]), false);
  assert.equal(isChromium(undefined), false);
});

// Intake unchanged

function fields(html) {
  return [...html.matchAll(/<(input|textarea)\b([^>]*)>/g)].map(([, tag, attrs]) => {
    const get = (k) => attrs.match(new RegExp(`\\b${k}="([^"]*)"`))?.[1] ?? null;
    return { tag, name: get('name'), type: get('type'), value: get('value'), minlength: get('minlength'), maxlength: get('maxlength') };
  });
}

test('the request form keeps its fields and limits', async () => {
  const html = await read('public/requests.html');
  assert.match(html, /<form id="request-form"/);
  assert.deepEqual(fields(html.slice(html.indexOf('<form id="request-form"'), html.indexOf('</form>'))), [
    { tag: 'input', name: 'alternativeTo', type: null, value: null, minlength: '2', maxlength: '80' },
    { tag: 'textarea', name: 'why', type: null, value: null, minlength: '10', maxlength: '1000' },
    { tag: 'input', name: 'platforms', type: 'checkbox', value: 'macos', minlength: null, maxlength: null },
    { tag: 'input', name: 'platforms', type: 'checkbox', value: 'windows', minlength: null, maxlength: null },
    { tag: 'input', name: 'platforms', type: 'checkbox', value: 'linux', minlength: null, maxlength: null },
  ]);
  assert.match(html, /id="request-notice"/);
  assert.match(html, /id="requests"/);
});

test('the report form keeps its fields and limits', async () => {
  const html = await read('public/app.html');
  assert.deepEqual(fields(html.slice(html.indexOf('<form id="report-form"'), html.indexOf('</form>'))), [
    { tag: 'input', name: 'title', type: null, value: null, minlength: '5', maxlength: '120' },
    { tag: 'textarea', name: 'details', type: null, value: null, minlength: '10', maxlength: '2000' },
    { tag: 'input', name: 'version', type: null, value: null, minlength: null, maxlength: '40' },
    { tag: 'input', name: 'os', type: null, value: null, minlength: null, maxlength: '40' },
  ]);
  for (const id of ['report-notice', 'reports', 'reports-section']) assert.ok(html.includes(`id="${id}"`), id);
  assert.match(html, /data-kind="bug"/);
  assert.match(html, /data-kind="feature"/);
});

test('the site renders text with textContent, never innerHTML', async () => {
  for (const path of await files(join(ROOT, 'public/js'))) {
    assert.doesNotMatch(await readFile(path, 'utf8'), /innerHTML|outerHTML|insertAdjacentHTML|document\.write/, relative(ROOT, path));
  }
});

// No build, no dependency

test('package.json has no dependencies and no build script', async () => {
  const pkg = JSON.parse(await read('package.json'));
  assert.equal(pkg.dependencies, undefined);
  assert.equal(pkg.devDependencies, undefined);
  assert.equal(pkg.scripts?.build, undefined);
});

// Dark only, reduced transparency and motion, system fonts

test('the stylesheet ships dark only and honours reduced transparency and motion', async () => {
  const css = await read('public/css/styles.css');
  assert.match(css, /color-scheme:\s*dark;/);
  assert.doesNotMatch(css, /prefers-color-scheme/);
  assert.match(css, /@media \(prefers-reduced-transparency: reduce\)/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
  assert.match(css, /system-ui, -apple-system, "Segoe UI", Roboto, sans-serif/);
  assert.doesNotMatch(css, /@font-face|@import/);
  assert.match(css, /:focus-visible\s*{\s*outline: 2px solid var\(--scale\);\s*outline-offset: 2px;/);
  assert.match(css, /url\("\/brand\/wallpaper\.svg"\)/);
});

// Design tokens, glass, wallpaper, Discover tiles, app page and phones (GETRUSTY-43, docs/design.md)

const stylesheet = (await read('public/css/styles.css')).replace(/\/\*[\s\S]*?\*\//g, '');
const rootBody = stylesheet.match(/:root\s*{([^}]*)}/)[1];
const tokens = Object.fromEntries([...rootBody.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, k, v]) => [k, v.trim()]));
const components = stylesheet.replace(/:root\s*{[^}]*}/, '');
const declarations = [...components.matchAll(/([\w-]+)\s*:\s*([^;{}]+);/g)].map(([, prop, value]) => ({ prop, value: value.trim() }));

/** The declarations of the first rule whose selector list is exactly `selector`. */
function rule(selector) {
  const esc = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/\s+/g, '\\s+');
  const m = new RegExp(`(?:^|})\\s*${esc}\\s*{([^}]*)}`).exec(components);
  assert.ok(m, `rule ${selector}`);
  return m[1];
}

/** The body of an at-rule block such as "@media (max-width: 430px)". */
function block(prelude) {
  const start = components.indexOf(prelude);
  assert.ok(start >= 0, prelude);
  let depth = 0;
  for (let i = components.indexOf('{', start); i < components.length; i++) {
    if (components[i] === '{') depth++;
    else if (components[i] === '}' && --depth === 0) return components.slice(components.indexOf('{', start) + 1, i);
  }
  throw new Error(`unclosed ${prelude}`);
}

test('component rules hold no raw colours: hex and rgb() live only in :root', () => {
  assert.doesNotMatch(components, /#[0-9a-f]{3,8}\b/i);
  assert.doesNotMatch(components, /\b(rgba?|hsla?)\(/i);
});

test('radii are 8/12/20/999 tokens and every border-radius uses them', () => {
  assert.equal(tokens['--r-sm'], '8px');
  assert.equal(tokens['--r-md'], '12px');
  assert.equal(tokens['--r-lg'], '20px');
  assert.equal(tokens['--r-pill'], '999px');
  const radii = declarations.filter((d) => d.prop === 'border-radius');
  assert.ok(radii.length > 5);
  for (const d of radii) assert.match(d.value, /^(var\(--r-(sm|md|lg|pill)\)|inherit|0)$/, d.value);
});

test('spacing is on a 4pt grid of tokens, and padding, margin and gap use only those', () => {
  const steps = Object.entries(tokens).filter(([k]) => /^--s-\d+$/.test(k));
  assert.ok(steps.length >= 6);
  for (const [k, v] of steps) assert.equal(Number.parseInt(v, 10) % 4, 0, k);
  for (const d of declarations.filter((x) => /^(padding|margin|gap|row-gap|column-gap)(-|$)/.test(x.prop))) {
    assert.doesNotMatch(d.value, /\d+(\.\d+)?(px|rem|em)\b/, `${d.prop}: ${d.value}`);
  }
});

test('shadows are tokens', () => {
  for (const k of ['--shadow-panel', '--shadow-lift', '--icon-shadow', '--icon-glow', '--glass-shadow']) assert.ok(tokens[k], k);
  for (const d of declarations.filter((x) => x.prop === 'box-shadow')) assert.match(d.value, /^(none|var\(--[\w-]+\)(,\s*var\(--[\w-]+\))*)$/, d.value);
});

test('docs/design.md lists every :root custom property', async () => {
  const doc = await read('docs/design.md');
  for (const k of Object.keys(tokens)) assert.ok(doc.includes(`\`${k}\``), k);
});

test('glass: 28px blur at 160% saturation, top inner highlight, gradient border and a solid fallback', () => {
  assert.equal(tokens['--glass-blur'], 'blur(28px) saturate(160%)');
  assert.match(tokens['--glass-highlight'], /^inset 0 1px 0 /);
  assert.match(tokens['--glass-shadow'], /var\(--glass-highlight\)/);
  assert.match(tokens['--glass-edge'], /^linear-gradient\(135deg,/);
  const alphas = [...tokens['--glass-edge'].matchAll(/\/ ([\d.]+)\)/g)].map((m) => Number(m[1]));
  assert.ok(alphas[0] > alphas.at(-1), 'the edge is lighter at the top left');
  const glass = rule('.glass');
  assert.match(glass, /background: var\(--glass-fill\);/);
  assert.match(glass, /-webkit-backdrop-filter: var\(--glass-blur\);/);
  assert.match(glass, /\bbackdrop-filter: var\(--glass-blur\);/);
  assert.match(glass, /box-shadow: var\(--glass-shadow\);/);
  assert.match(block('@supports (mask-composite: exclude)'), /\.glass::before\s*{[^}]*background: var\(--glass-edge\);/);
  assert.match(block('@supports not ((backdrop-filter: blur(1px))'), /\.glass,\s*\.row\s*{\s*background: var\(--glass-solid\);/);
});

/** WCAG contrast of two sRGB colours. */
function contrast(a, b) {
  const lum = ([r, g, b2]) =>
    [r, g, b2].map((c) => {
      const s = c / 255;
      return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
    }).reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}
const hex = (v) => [1, 3, 5].map((i) => Number.parseInt(v.slice(i, i + 2), 16));

test('text on glass meets AA contrast, even over the brightest wallpaper tone', () => {
  const [r, g, b, alpha] = tokens['--glass-fill'].match(/rgb\((\d+) (\d+) (\d+) \/ ([\d.]+)\)/).slice(1).map(Number);
  const under = hex(tokens['--accent']);
  const glass = [r, g, b].map((c, i) => c * alpha + under[i] * (1 - alpha));
  assert.ok(contrast(hex(tokens['--text']), glass) >= 4.5, 'text');
  assert.equal(tokens['--muted'], 'var(--scale)');
  assert.ok(contrast(hex(tokens['--scale']), glass) >= 4.5, 'muted');
});

test('the page shows the wallpaper under a vignette, with a scrim behind text and no flat darkening', () => {
  const wallpaper = rule('body::before');
  assert.match(wallpaper, /url\("\/brand\/wallpaper\.svg"\)/);
  assert.doesNotMatch(wallpaper, /gradient/);
  assert.match(rule('body::after'), /background: var\(--vignette\);/);
  assert.match(tokens['--vignette'], /^radial-gradient\(/);
  assert.match(components, /main > h1,\s*main > h2,\s*main > \.lede,\s*\.section-head,\s*footer\.site p\s*{\s*background: var\(--scrim\);/);
  assert.doesNotMatch(components, /linear-gradient\(180deg/);
});

test('the wallpaper is steel plate with 3 turbulence octaves or fewer and no stretched (streaky) noise', async () => {
  const svg = await read('public/brand/wallpaper.svg');
  const turbulence = [...svg.matchAll(/<feTurbulence\b[^>]*>/g)].map((m) => m[0]);
  assert.ok(turbulence.length >= 4);
  for (const t of turbulence) {
    const octaves = Number(t.match(/numOctaves="(\d+)"/)?.[1] ?? 1);
    assert.ok(octaves <= 3, t);
    const [fx, fy = fx] = t.match(/baseFrequency="([^"]+)"/)[1].trim().split(/\s+/).map(Number);
    assert.ok(Math.max(fx, fy) / Math.min(fx, fy) <= 1.5, `stretched noise draws streaks: ${t}`);
  }
  assert.doesNotMatch(svg, /streak/i);
  assert.match(svg, /id="pits"/);
  assert.match(svg, /id="flecks"/);
  assert.match(svg, /id="rivets"/);
});

test('tiles: auto-fill 260px grid, equal heights, 64px icon, 2-line tagline and a 2px lift off under reduced motion', () => {
  const tiles = rule('.tiles');
  assert.match(tiles, /grid-template-columns: repeat\(auto-fill, minmax\(260px, 1fr\)\);/);
  assert.match(tiles, /grid-auto-rows: 1fr;/);
  assert.match(rule('.tile .app-icon'), /width: 64px; height: 64px;/);
  const clamp = rule('.tile .tagline');
  assert.match(clamp, /-webkit-line-clamp: 2;/);
  assert.match(clamp, /\bline-clamp: 2;/);
  assert.match(rule('.tile'), /transform var\(--lift\)/);
  assert.equal(tokens['--lift'], '150ms ease');
  assert.match(rule('.tile:hover,\n.tile:focus-within'), /transform: translateY\(-2px\);/);
  assert.match(block('@media (prefers-reduced-motion: reduce)'), /\.tile:hover,\s*\.tile:focus-within\s*{\s*transform: none;/);
  assert.equal(tokens['--measure'], '65ch');
  assert.match(rule('.tile-body'), /max-width: var\(--measure\);/);
  assert.match(rule('.hero-body'), /max-width: var\(--measure\);/);
});

test('app page: 128px glowing icon, name at 40px/700, stat values at 20px/600', () => {
  assert.match(rule('.head-panel .app-icon'), /width: 128px; height: 128px;/);
  assert.match(rule('.app-icon.glow'), /filter: var\(--icon-glow\);/);
  const name = rule('.head-text h1');
  assert.match(name, /font-size: 40px;/);
  assert.match(name, /font-weight: 700;/);
  const stat = rule('.stat dd');
  assert.match(stat, /font-size: 20px;/);
  assert.match(stat, /font-weight: 600;/);
});

test('phones: full-width Get, one column of tiles, nothing wider than the screen, 44px targets', () => {
  const phone = block('@media (max-width: 430px)');
  assert.match(phone, /\.tiles, \.grid\s*{\s*grid-template-columns: minmax\(0, 1fr\);/);
  assert.match(phone, /\.get-btn,[^{]*{\s*width: 100%;/);
  assert.match(rule('body'), /overflow-x: clip;/);
  assert.equal(tokens['--target'], '44px');
  for (const sel of ['.btn', '.nav-item', '.brand', '.skip-link', '.menu a', 'input, textarea, select']) assert.match(rule(sel), /min-height: var\(--target\);/, sel);
  assert.match(rule('.menu-btn'), /width: var\(--target\);\s*height: var\(--target\);/);
});
