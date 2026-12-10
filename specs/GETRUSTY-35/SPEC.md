# Redesign the Rusty site as a dark liquid-glass app catalogue on a rust wallpaper

The public site becomes a dark-only desktop catalogue: a glass sidebar shell over a rust wallpaper that Rusty draws itself (SVG), a Discover page with a featured card and tiles, and an app page with an OS-aware Get button. Every number on it comes from `public/catalog/apps.json`.

## Goal

Visitors should get a calm, native-feeling desktop app catalogue (sidebar, featured card, app grid, app detail page) instead of today's plain card list. Rusty lists only a few apps, so the pages show real catalogue data only: no ratings, reviews, charts, accounts or invented numbers. The two built apps get a page that offers the right download for the visitor's computer while still listing every build.

## Today

- Five static pages in `public/`: `index.html` (catalogue grid), `app.html?app=<slug>` (status, name, summary, credit, bug/feature tabs and form, list of reports), `requests.html` (request form and votes), `about.html` (how it works), `404.html` (bare, no header, footer or banner).
- Each page except 404 repeats the same banner ("Proof of concept, not launched. Nothing has been built yet: ..."), a header with the brand (`/brand/rusty.svg` + "Rusty") and a top nav (Catalogue, Request an app, How it works), and the footer disclaimer.
- `public/css/styles.css` has a light scheme and a `prefers-color-scheme: dark` override, system fonts, no motion.
- `public/js/catalog.js`: `loadCatalog`, `el` (DOM builder using text nodes), `statusTag`, `creditLine`, `downloadLabel` (macOS chip read from the file name), `appCard` (card with every download link). `home.js` renders all cards; `app-page.js` renders the head and runs the report form; `requests.js` runs the request form and votes; `backend.js` holds Firestore access, `LIMITS` and `clean`.
- The app page shows no downloads today; only the Discover cards do.
- Catalogue: two `beta` entries (`maccy-alternative`, `explain-and-send-screenshots-alternative`, both `Utilities`, four downloads each, version 0.1.0 in the file names, `-macos-arm64` vs `-macos-aarch64` naming) and one `placeholder` (`example-notes`, `Productivity`, no downloads).
- Tests (`npm test` = `node --test tests/*.test.mjs`): `tests/guardrails.test.mjs` (catalogue rules, banned phrase, "<app> in Rust", images only in `public/brand/` or `public/favicon.svg`), `tests/catalog.test.mjs` (catalogue content and `downloadLabel`), `tests/bridge.test.mjs`.
- `.github/diff-coverage` measures coverage of changed `.js`/`.mjs` lines.

## Change

### Shell (every page: Discover, app page, Requests, How it works, 404)

- Layout: a fixed wallpaper layer, then a two-column grid: a glass sidebar (about 240px) and a content column. The content column holds the banner, the page content (`<main>`) and the footer disclaimer.
- Sidebar, top to bottom: brand link (`/brand/rusty.svg` + "Rusty", to `/`); on Discover only, a search field with a visible or visually-hidden label "Search apps"; nav `aria-label="Main"` with Discover (`/`), one link per catalogue category (`/?category=<name>`, URL-encoded), Requests (`/requests.html`), How it works (`/about.html`). The current page (or current category) has `aria-current="page"`.
- The shell is static HTML in each page (no build step, no shift while JS loads). The category links are written into the HTML; a test keeps them equal to the catalogue's categories (see Tests).
- Narrow screens (below about 760px): the sidebar becomes a top bar with the brand and a menu button (`aria-label="Open menu"`, `aria-expanded`, `aria-controls` pointing at the nav). Enter/Space toggle it, Escape closes it and returns focus to the button, choosing a link closes it. Without JS the nav stays visible (the collapsed state applies only when `shell.js` has marked the document as scripted).
- Banner text becomes: "Proof of concept, not launched. Two apps are real betas you can download; other entries are placeholder examples." Footer disclaimer text stays word for word. The 404 page gains the banner, sidebar and footer, keeps "Not found" and a link back to Discover.
- New module `public/js/shell.js` (DOM only): menu toggle, marks the active category on Discover, and turns on refraction when `supportsRefraction` says so. Loaded as a module on every page, including `about.html` and `404.html`.

### Discover (`index.html`, `home.js`)

- Heading and lede stay (the lede keeps today's meaning; "Rusty collects alternatives to bloated desktop apps, rewritten in Rust" is fine, it is not "<app> in Rust").
- Featured card: the first `beta` or `stable` entry in catalogue order (`pickFeatured`), large glass card with its icon, name, "Alternative to X", status and category tags, the summary (clamped to a few lines with CSS, never rewritten) and a "View" link to its app page. Hidden while a search or category filter is active.
- Tile grid: one tile per entry (`filterApps` result): icon, name, "Alternative to X", status tag, category. The whole tile is one link to `/app.html?app=<slug>`. Download buttons move from the tiles to the app page. Placeholder entries keep their Placeholder tag.
- Search filters live as the visitor types, by name or summary, case-insensitive, ignoring surrounding spaces; a category from `?category=` narrows the same list. No match shows "No apps match your search." The "Missing something? Request an app" link stays.
- The featured card and grid reserve their height (min-height, fixed icon sizes) so loading does not shift the layout.

### App page (`app.html`, `app-page.js`)

- Head: big icon (128px, `width`/`height` set), name, "Alternative to X", status tag.
- Get area: one primary button per download chosen by `pickPrimaryDownloads` for the detected OS; each reads "Get for <platform>" (for example "Get for macOS (Apple Silicon)") and is a link to the release asset. When the OS is macOS and the chip is unknown, both macOS builds are primary. When the OS is unknown or has no build, there is no primary button and the Other platforms menu is the way in.
- "Other platforms" is a disclosure button (`aria-expanded`, `aria-controls`) opening a glass menu listing every download of the entry with `downloadLabel` text. Escape closes it.
- No downloads (placeholder, requested, planned): a disabled "No download yet" button and no menu.
- Stats row from `appStats(app)`, exactly six items in this order: Status (label), Version (from download file names; "Not released" when none), Platforms (macOS, Windows, Linux names or "None yet"), Category, Licence/Credit (credit present: "<licence>, credits <project>" linked to the credit URL; absent: "Independent build"), Source ("View source" link to `source`, or "Not published").
- Then the description (the summary, unchanged text) and the credit line, then today's tabs, report form and "Reported so far" list, with the same ids, fields, limits and behaviour. "App not found" behaviour stays.

### Pure logic (`public/js/logic.js`, new, no DOM access at import or call time)

- `detectPlatform({ userAgent, platform, uaPlatform, architecture })` returns `{ os: 'macos' | 'windows' | 'linux' | null, arch: 'arm64' | 'x64' | null }`. Android, iOS/iPadOS and ChromeOS give `os: null`. On macOS the arch comes only from `architecture` (Client Hints, `arm` → arm64, `x86` → x64); the "Intel Mac OS X" user-agent token never sets x64. Windows/Linux read `ARM64`/`aarch64` or `x86_64`/`Win64`/`x64` when present, else null.
- `downloadArch(url)` returns `'arm64'` (arm64, aarch64, apple-silicon), `'x64'` (x86_64, x64, amd64, intel) or null, from the file name only.
- `platformLabel(download)` gives "macOS (Apple Silicon)", "macOS (Intel)", "Windows", "Linux"; `downloadLabel` in `catalog.js` becomes "Download for " + that, keeping today's output.
- `pickPrimaryDownloads(downloads, { os, arch })`: no os or no build for it gives []; if arch is known and a build for that os matches it, that one; if only one build for the os, that one; otherwise every build for the os (so macOS with unknown chip returns both).
- `parseVersion(url)` returns the `x.y.z` version (optional leading `v`) from the file name, or null. `appVersion(app)` returns the shared version, the distinct versions joined with ", " when they differ, or null when none parse.
- `filterApps(apps, { query, category })`, `pickFeatured(apps)`, `categoriesOf(apps)` (unique, in first-seen order), `appStats(app)` (array of `{ label, value, href? }`).
- `iconFor(slug)` returns `/brand/icons/<slug>.svg` when the slug is in the exported `ICON_SLUGS` list, otherwise `/brand/icons/fallback.svg`.
- `supportsRefraction({ brands })` is true only when the browser's Client Hints brands include Chromium.
- `home.js` and `app-page.js` read `navigator`, call these, and render with `el` (text nodes only). `getHighEntropyValues(['architecture'])` is awaited where available, with a short fallback to arch null; the page renders the "both macOS builds" state first only if that does not shift the layout (reserve the button row height).

### Artwork (`public/brand/`)

- `public/brand/wallpaper.svg`: procedural weathered rusted steel, hand-written SVG: base gradient in the palette, `feTurbulence` + `feColorMatrix`/lighting for pitting and oxide scale, a few soft streaks. No embedded rasters, no external references. Kept subtle by a dark overlay in CSS. Kept small (target under 10 KB).
- `public/brand/icons/maccy-alternative.svg` (stacked clipboard sheets), `public/brand/icons/explain-and-send-screenshots-alternative.svg` (a selection frame with an arrow), `public/brand/icons/fallback.svg` (Rusty mark on an oxide tile). Rusty's own simple shapes on a rounded oxide square; they must not resemble the replaced apps' logos.

### Design note

- Palette: iron #1a0d08 (page base, solid panels), dark oxide #3b1a0e (raised surfaces, inputs), rust brown #5a2612 (borders, tags), rust #7a3416 (hover fills), burnt orange #9c4a1f (primary button fill with near-white text), oxide orange #b8642c (accent: focus rings, active nav marker, icons, selected tab border), pale scale #c9a58a (secondary text, links). Body text is a warm near-white (about #f3e6da). Every text/background pair meets 4.5:1; #b8642c is used for non-text accents and large text only, because it falls just under 4.5:1 on iron.
- Glass recipe (one `.glass` class plus a `.glass-lg` variant): fill iron at about 55% opacity; `backdrop-filter: blur(24px) saturate(140%)` with the `-webkit-` prefix; 1px border of pale scale at about 14% opacity; top inner highlight `inset 0 1px 0` white at about 8%; soft shadow `0 12px 32px` black at about 35%; radii 22px (panels), 28px (featured card, sidebar), 14px (tiles, buttons, inputs). `.glass-lg` adds refraction on Chromium only: `shell.js` adds an inline SVG `feDisplacementMap` filter (built with `createElementNS`) and a `refract` class on the root, and the CSS then prepends `url(#refract)` to the backdrop filter.
- Components: shell (sidebar / top bar with menu), banner strip, featured card, app tile, status and category tags, stats row (six cells, wraps on narrow screens), Get button and Other platforms menu, glass form panel (inputs on dark oxide), request and report rows, notices.
- Motion: short hover/press transitions (150ms) and the menu open fade only.
- Dark only: `color-scheme: dark`, no `prefers-color-scheme` rules.
- `@media (prefers-reduced-transparency: reduce)`: panels use solid iron/dark oxide fills, no backdrop filter, no refraction. `@media (prefers-reduced-motion: reduce)`: transitions and animations off.
- Fonts: the existing system stack only. Visible `:focus-visible` outline 2px oxide orange with 2px offset on links, buttons, inputs and tiles.

### Files likely to change

`public/index.html`, `public/app.html`, `public/requests.html`, `public/about.html`, `public/404.html`, `public/css/styles.css`, `public/js/catalog.js`, `public/js/home.js`, `public/js/app-page.js`; new `public/js/logic.js`, `public/js/shell.js`, `public/brand/wallpaper.svg`, `public/brand/icons/*.svg`, `tests/site.test.mjs`; `AGENTS.md` layout table may mention the new modules. `public/js/requests.js` only if a class name changes. Not changed: `firestore.rules`, `public/js/backend.js`, `public/catalog/apps.json`, `scripts/guardrails.mjs`, `package.json`.

## Decisions

- Shell markup is static in each HTML page, not injected by JS: no build step, works without JS, no layout shift. Cost: five copies; a test checks they match.
- Sidebar categories are static links, kept in step with the catalogue by a test, rather than rendered from the catalogue at runtime, to avoid a layout shift in the sidebar.
- Nav labels follow the brief (Discover, Requests, How it works); "existing header text" is read as the brand "Rusty" with its logo, which stays.
- Download buttons move off the tiles onto the app page, which now owns downloads; tiles stay simple links.
- Featured = first `beta`/`stable` entry in catalogue order: no new catalogue field, so `checkCatalog` stays unchanged.
- Licence/Credit shows the credit's licence when there is one, else "Independent build": the catalogue has no licence field for Rusty's own code, and the brief forbids invented data.
- Version is parsed from release file names because the catalogue has no version field. All downloads agree: that version. Downloads with different versions: the distinct versions joined with ", ". No download or none parse: "Not released".
- macOS chip detection never trusts the user-agent string (Apple Silicon Macs report Intel), so most macOS visitors see both builds; Chromium with Client Hints gets one.
- Refraction is gated by a pure Client Hints brand check, because CSS cannot detect support for SVG filters inside `backdrop-filter`.
- New pure functions live in a new `logic.js` so Node can import them without a DOM; `downloadLabel` stays in `catalog.js` with the same output so the existing test still holds.
- The 404 page gets the full shell (banner, sidebar, footer) as the brief asks.
- Assumption: "the request form, votes ... stay unchanged" allows restyling and moving them into glass panels, as long as ids, field names, limits, messages and behaviour stay.

## Out of scope

- A light theme, user accounts, ratings, reviews, download counts, charts or any statistic not in `apps.json`.
- Changes to `firestore.rules`, Firestore data, the intake bridge, the catalogue schema or entries.
- Screenshots of apps, web fonts, raster images, third-party icons or logos.
- A build step, bundler, framework or any npm dependency.
- Signing or changing the release builds.

## Acceptance criteria

- Discover, the app page, Requests, How it works and 404 all use the new glass sidebar shell over the generated rust wallpaper, and the narrow layout collapses the sidebar to a top bar with a keyboard-operable menu button.
- The wallpaper and the per-app icons are SVG files under public/brand/ (icons at public/brand/icons/<slug>.svg). No raster photos or third-party logos are added, and an unknown slug gets the fallback icon.
- Node tests in tests/ cover pure exported functions for OS/arch detection, picking the primary download (both macOS builds shown when arch is unknown), parsing the version from file names, catalogue search filtering by name or summary, and icon choice by slug.
- The app page shows only catalogue-derived stats (Status, Version, Platforms, Category, Licence/Credit, Source) and has no ratings, reviews or invented numbers. Its Get button and Other platforms menu list every download.
- The request form fields, their limits and the vote buttons behave as before, and firestore.rules is unchanged.
- Only a dark theme ships. With prefers-reduced-transparency the panels render solid, and with prefers-reduced-motion animations are off.
- npm test passes, including the guardrails: the banned marketplace phrase and '<app> in Rust' wording appear nowhere in public/, and there is no build step and no runtime dependency.
- Icon buttons have aria labels, focus rings are visible, and pages render without horizontal scrolling at 360px wide.
- The spec contains a short design note describing the palette, the glass recipe and the components.

## Tests

New `tests/site.test.mjs` (Node test runner, reads files and imports `public/js/logic.js`, `public/js/catalog.js` and `LIMITS` from `public/js/backend.js`):

1. Shell: each of the five HTML pages contains the sidebar shell markup (shell container, brand, nav `aria-label="Main"` with Discover, Requests, How it works), the menu button with `aria-label`, `aria-expanded` and `aria-controls`, the new banner text, the unchanged footer disclaimer, and loads `/js/shell.js`; each page's category links equal `categoriesOf(catalog.apps)`. `styles.css` references `/brand/wallpaper.svg`. Keyboard behaviour of the menu is checked by hand at review (see Risks).
2. Artwork: `public/brand/wallpaper.svg` and `public/brand/icons/<slug>.svg` for every slug in `ICON_SLUGS` plus `fallback.svg` exist, parse as SVG text, contain no `<image`, no `href="http` and no base64 data; `iconFor('no-such-app')` returns the fallback; `iconFor` of each icon slug returns its file. The existing guardrail test still rejects images outside `public/brand/`.
3. Pure logic: `detectPlatform` on sample user agents (macOS Safari, macOS Chrome with and without `architecture: 'arm'`/`'x86'`, Windows x64, Windows ARM64, Ubuntu Firefox, Android, iPhone, ChromeOS); `pickPrimaryDownloads` on both catalogue apps (macOS unknown chip gives both macOS builds, macOS arm64 gives the arm64 build for both the `arm64` and `aarch64` file names, Windows gives one, unknown OS gives []); `parseVersion` (`-0.1.0-`, `-v1.2.3.zip`, no version gives null) and `appVersion`; `filterApps` by name, by summary, case and spaces, by category, and no match; `pickFeatured` skips placeholders.
4. App page: `appStats` returns exactly the six labels in order for each catalogue entry, with values from the entry (placeholder: "Not released", "None yet", "Not published"); the union of primary picks and the menu list equals all downloads (menu lists every download); `downloadLabel` output unchanged (existing `tests/catalog.test.mjs`).
5. Forms: in `requests.html` and `app.html` the form ids, field names, `minlength`/`maxlength` match today's values and `LIMITS`; the vote button code in `requests.js` is unchanged in behaviour (reviewed in the diff). `firestore.rules` unchanged: shown by the pull request diff (no change to the file).
6. Theme: `styles.css` contains `color-scheme: dark`, no `prefers-color-scheme` rule, a `prefers-reduced-transparency: reduce` block that sets `backdrop-filter: none` and a solid background, and a `prefers-reduced-motion: reduce` block that turns transitions and animations off.
7. Guardrails and conventions: existing guardrail tests pass; `package.json` has no `dependencies` and no `build` script; no file in `public/js/` uses `innerHTML`, `outerHTML` or `insertAdjacentHTML`; every `src=`/`url(` image reference in `public/` points under `/brand/` or to `/favicon.svg`.
8. Accessibility and 360px: `:focus-visible` rule present in CSS; every `<button>` without visible text has `aria-label` (static check on HTML and on `el('button', ...)` calls); `html, body` have no fixed widths over 360px, and long text uses `overflow-wrap`. A manual check at 360px wide in a browser (no horizontal scroll on all five pages) is part of review.
9. Design note: this file's "Design note" section.

## Risks

- `backdrop-filter` and `feTurbulence` are expensive: a large wallpaper with turbulence can make scrolling slow. Keep the wallpaper on one fixed layer, small, and check scrolling on a low-end machine.
- Refraction via `url()` in `backdrop-filter` is Chromium-only and can render oddly; it must stay behind the Client Hints check and off under reduced transparency.
- Contrast of text on translucent glass depends on the wallpaper behind it; reviewers should check the darkest and lightest wallpaper areas.
- Five copies of the shell can drift; test 1 guards the important parts.
- `.github/diff-coverage` measures changed JS lines: DOM code in `shell.js`, `home.js` and `app-page.js` is not covered by Node tests. Keep logic in `logic.js` and the DOM files thin.
- OS detection: wrong picks send a visitor to the wrong build; the Other platforms menu always lists all builds as a safety net.
- Guardrails scan every text file, including this spec and the SVGs: the banned phrase must not appear in names, ids or comments.
