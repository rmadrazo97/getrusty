// Rusty's product rules, as code. `npm test` runs them (tests/guardrails.test.mjs), so a change
// that breaks one fails CI. The rules:
//   1. A catalogue entry is an original Rusty app with its own name. Entries have no
//      alternativeTo field, and neither the name nor the summary says "alternative to X" or
//      "X alternative"; the name does not say "in Rust". On the site (public/), no HTML page or
//      JavaScript file says "alternative to X" or "X alternative" either. Exempt: the requests
//      form's internal alternativeTo field name and the slug redirect map (old slugs).
//   2. No logos or artwork of other apps: the only images allowed are Rusty's own, in
//      public/brand/ (and public/favicon.svg), and catalogue entries have no image fields.
//   3. One phrase is banned everywhere (the name of a certain vendor's app marketplace). It is
//      built from parts here so this file does not contain it.
//   4. A placeholder or requested entry has no downloads; every download is a GitHub Releases
//      asset over https.
//   5. An entry based on an open-source project credits it: project, https URL and licence.
import { readdir, readFile } from 'node:fs/promises';
import { extname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = fileURLToPath(new URL('..', import.meta.url));

export const BANNED_PHRASE = new RegExp(['app', 'store'].join('[\\s_-]*'), 'i');
const IMAGE_EXT = new Set(['.png', '.jpg', '.jpeg', '.gif', '.webp', '.svg', '.ico', '.avif', '.bmp', '.icns']);
const TEXT_EXT = new Set(['.md', '.html', '.css', '.js', '.mjs', '.json', '.yml', '.yaml', '.rules', '.txt', '.toml', '.rs']);
const SKIP_DIRS = new Set(['.git', 'node_modules', 'target', '.firebase']);
const ENTRY_KEYS = ['slug', 'name', 'status', 'summary', 'category', 'platforms', 'downloads', 'source', 'credit'];
const CREDIT_KEYS = ['project', 'url', 'license'];
const STATUSES = ['placeholder', 'requested', 'planned', 'beta', 'stable'];
const NOT_BUILT = ['placeholder', 'requested', 'planned'];
const PLATFORMS = ['macos', 'windows', 'linux'];
// "alternative to X" or "X alternative": any use of "alternative" as a noun for the app.
export const ALTERNATIVE = /\balternatives?\b/i;
const RELEASE_URL = /^https:\/\/github\.com\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+\/releases\/download\/[^\s]+$/;

export async function walk(dir = ROOT) {
  const out = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const path = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...(await walk(path)));
    else out.push(path);
  }
  return out;
}

const SITE_SCRIPT_EXT = new Set(['.js', '.mjs']);
// The slug redirect map (public/js/redirects.js) keeps old slugs, some of which say "alternative".
const REDIRECT_MAP = /SLUG_REDIRECTS\s*=\s*Object\.freeze\(\{[^}]*\}\)/g;

/** Visible text of a site file with the exempt parts (field name, redirect map) taken out. */
export function visibleSiteText(text) {
  return text.replace(REDIRECT_MAP, '').replace(/\balternativeTo\b/g, '');
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Problems with the catalogue file's content, as readable strings. Empty means valid. */
export function checkCatalog(data) {
  const problems = [];
  if (!data || data.version !== 1 || !Array.isArray(data.apps)) return ['catalogue: needs {"version": 1, "apps": [...]}'];
  const slugs = new Set();
  for (const [i, app] of data.apps.entries()) {
    const at = `apps[${i}]${app?.slug ? ` (${app.slug})` : ''}`;
    if (!app || typeof app !== 'object') {
      problems.push(`${at}: not an object`);
      continue;
    }
    for (const k of Object.keys(app)) {
      if (k === 'alternativeTo') problems.push(`${at}: no alternativeTo field: an entry is an original app with its own name`);
      else if (!ENTRY_KEYS.includes(k)) problems.push(`${at}: unknown field "${k}" (no logos or images)`);
    }
    for (const k of ENTRY_KEYS) if (!(k in app)) problems.push(`${at}: missing field "${k}"`);
    if (typeof app.slug !== 'string' || !/^[a-z0-9][a-z0-9-]{0,62}$/.test(app.slug)) problems.push(`${at}: slug must be lower-case letters, digits and dashes`);
    if (slugs.has(app.slug)) problems.push(`${at}: duplicate slug`);
    slugs.add(app.slug);
    for (const k of ['name', 'summary']) {
      if (typeof app[k] !== 'string' || !app[k].trim()) problems.push(`${at}: ${k} must be non-empty text`);
    }
    if (!STATUSES.includes(app.status)) problems.push(`${at}: status must be one of ${STATUSES.join(', ')}`);
    for (const k of ['name', 'summary']) {
      if (typeof app[k] === 'string' && ALTERNATIVE.test(app[k])) {
        problems.push(`${at}: the ${k} must not present the app as an alternative ("alternative to X" or "X alternative")`);
      }
    }
    if (typeof app.name === 'string' && /\bin rust\b/i.test(app.name)) problems.push(`${at}: the name must not say "in Rust"`);
    if (app.status === 'placeholder' && !/placeholder|example/i.test(`${app.name} ${app.summary}`)) {
      problems.push(`${at}: a placeholder must say so in its name or summary`);
    }
    if (!Array.isArray(app.platforms) || app.platforms.some((p) => !PLATFORMS.includes(p))) {
      problems.push(`${at}: platforms must be a list of ${PLATFORMS.join(', ')}`);
    }
    if (!Array.isArray(app.downloads)) {
      problems.push(`${at}: downloads must be a list`);
    } else {
      if (NOT_BUILT.includes(app.status) && app.downloads.length) problems.push(`${at}: a ${app.status} entry has no downloads`);
      for (const d of app.downloads) {
        if (!d || !PLATFORMS.includes(d.platform) || typeof d.url !== 'string' || !RELEASE_URL.test(d.url)) {
          problems.push(`${at}: each download is {platform, url} with a GitHub Releases https URL`);
        }
      }
    }
    if (app.source !== null && (typeof app.source !== 'string' || !app.source.startsWith('https://github.com/'))) {
      problems.push(`${at}: source is null or a https://github.com/ URL`);
    }
    if (app.credit !== null && app.credit !== undefined) {
      const c = app.credit;
      const ok =
        typeof c === 'object' &&
        Object.keys(c).every((k) => CREDIT_KEYS.includes(k)) &&
        CREDIT_KEYS.every((k) => typeof c[k] === 'string' && c[k].trim()) &&
        c.url.startsWith('https://');
      if (!ok) problems.push(`${at}: credit is null or {project, url (https), license}`);
    }
  }
  return problems;
}

/**
 * Problems found in the text files and images under `root` (the repo by default). `otherApps`
 * names apps the site must never call "<app> in Rust".
 */
export async function checkTree(otherApps = [], root = ROOT) {
  const problems = [];
  const inRust = otherApps.map((a) => new RegExp(`${escape(a)}\\s+in\\s+rust`, 'i'));
  for (const path of await walk(root)) {
    const rel = relative(root, path).split('\\').join('/');
    const ext = extname(path).toLowerCase();
    if (IMAGE_EXT.has(ext) && !(rel.startsWith('public/brand/') || rel === 'public/favicon.svg')) {
      problems.push(`${rel}: images belong in public/brand/ and must be Rusty's own (no other apps' logos)`);
    }
    if (!TEXT_EXT.has(ext) && !rel.startsWith('.github/')) continue;
    if (rel === 'package-lock.json') continue;
    const text = await readFile(path, 'utf8');
    if (BANNED_PHRASE.test(text)) problems.push(`${rel}: uses a banned phrase (see scripts/guardrails.mjs, rule 3)`);
    // What visitors see: the site. Specs and notes may quote the rule itself.
    if (rel.startsWith('public/')) {
      for (const re of inRust) if (re.test(text)) problems.push(`${rel}: says "<app> in Rust"`);
      if ((ext === '.html' || SITE_SCRIPT_EXT.has(ext)) && ALTERNATIVE.test(visibleSiteText(text))) problems.push(`${rel}: presents an app as an alternative (rule 1)`);
    }
  }
  return problems;
}
