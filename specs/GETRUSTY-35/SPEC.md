# Redesign the Rusty site as a dark liquid-glass app catalogue on a rust wallpaper

One line (the checkout already carries most of this, so the build step checks it and closes any gaps): every public page moves into one dark glass sidebar shell over a Rusty-made rust wallpaper, with a Discover page (featured card, tiles, search), an app page with an OS-aware Get button, and pure, tested helper functions; intake (forms, votes, rules) is untouched.

## Goal

Visitors should get a calm, native-feeling desktop app catalogue: a sidebar, a featured card, a grid of app tiles and an app detail page. Glass panels float over a procedural rust wallpaper that Rusty draws itself. Rusty lists only a few apps, so every page shows real catalogue data only: no ratings, reviews, charts, accounts or invented numbers. The site ships dark only.

## Today

This checkout (`main`, commit `f60fe3b`) already contains most of the redesign that an earlier version of this spec describes. I read the code but could not run it: this step has no shell, so `npm test` was not run here.

- All five pages (`public/index.html`, `public/app.html`, `public/requests.html`, `public/about.html`, `public/404.html`) carry the glass sidebar (`<aside id="sidebar" class="sidebar glass large">`), the menu button (`aria-label="Open menu"`, `aria-expanded`, `aria-controls="site-menu"`), static category links (Productivity, Utilities), the new beta banner, the footer disclaimer and `/js/shell.js`. Only `index.html` has the search field.
- `public/js/shell.js` wires the menu (toggle, Escape returns focus, closing on a link, reset at 800px and up) and, on Chromium without reduced transparency, adds the `rusty-refract` SVG filter and the `refract` class.
- `public/js/logic.js` exports `iconFor`, `ICON_SLUGS`, `FALLBACK_ICON`, `detectPlatform`, `downloadArch`, `pickPrimaryDownloads`, `parseVersion`, `appVersion`, `filterApps`, `categoriesOf`, `pickFeatured`, `appStats`, `isChromium` and `countLabel`, with no DOM use.
- `public/css/styles.css` sets `color-scheme: dark`, has the glass variables with `backdrop-filter` and a solid fallback under `@supports not`, the `.refract .glass.large` rule, and `prefers-reduced-transparency` and `prefers-reduced-motion` blocks.
- `public/brand/` holds `rusty.svg`, `wallpaper.svg` and `icons/` (`maccy-alternative.svg`, `explain-and-send-screenshots-alternative.svg`, `fallback.svg`).
- Tests are in place: `tests/site.test.mjs` (shell markup, categories, artwork, every logic function, the six stats, intake fields and limits, textContent only, no dependencies, dark-only CSS), `tests/shell.test.mjs` (menu keyboard behaviour, refraction), `tests/home*.test.mjs` (featured card, tiles, search, category, error), `tests/app-page*.test.mjs` (Get button, Other platforms, stats, placeholder, unknown slug, forms), and the existing `tests/guardrails.test.mjs`, `tests/requests*.test.mjs`, `tests/catalog.test.mjs`.
- `package.json` has no dependencies and no build script; `npm test` runs `node --test tests/*.test.mjs`.
- `public/catalog/apps.json` holds two `beta` entries with downloads (`maccy-alternative`, `explain-and-send-screenshots-alternative`) and one `placeholder` (`example-notes`).

So the build step's job is to check the code against this spec, fix any gap it finds, and leave everything that already matches alone. It should not start again from scratch.

## Change

### Shell (all five pages)

- Every page (`index.html`, `app.html`, `requests.html`, `about.html`, `404.html`) uses the same static markup: a skip link, a glass sidebar (`<aside>` holding a `<nav aria-label="Main">`) and a content column holding the banner, `<main>` and the footer.
- Sidebar, top to bottom: the Rusty logo and name (link to `/`), Discover (`/`), one item per catalogue category (`/?category=<Category>`, today Productivity and Utilities, sorted by name), Requests (`/requests.html`), How it works (`/about.html`). On Discover a search field sits under the logo. The current page's item has `aria-current="page"`.
- Category items are written into the HTML (no runtime insertion, so no layout shift); a test checks they match the categories in `apps.json`.
- Below 800px wide the sidebar becomes a sticky glass top bar with the logo and a menu button (`aria-label="Open menu"`, `aria-expanded`, `aria-controls`). Enter or Space toggles it; Escape closes it and returns focus to the button; choosing an item closes it. At 800px and up the menu button is hidden and the sidebar is always shown.
- A new `public/js/shell.js` (ES module, loaded by every page, including `about.html` and `404.html`) wires the menu button and, on Chromium, turns on refraction (below). It has no other job.
- The banner text becomes: "Proof of concept, not launched. The two apps listed are real betas with unsigned downloads; other entries are placeholder examples."
- The brand name and the footer disclaimer stay word for word. The old top nav labels are replaced by the sidebar labels the brief names (Discover, Requests, How it works).

### Discover (`index.html`, `home.js`)

- A featured card: the first entry whose status is `beta` or `stable` and that has downloads, else the first entry. It shows the big icon, name, "Alternative to <app>", summary, status tag and a "View" link to the app page.
- A tile grid of all entries matching the current search and category (the featured entry is also in the grid). Each tile: icon, name, "Alternative to <app>", status tag, category, and a link to its app page. Placeholder tiles keep their placeholder tag.
- Search filters live by name or summary (case-insensitive, trimmed; empty shows all). `?category=` filters by category; an unknown category shows an empty state with a link back to Discover. A count line ("2 apps") is a real count of shown entries.
- Grid and featured card reserve their space while loading (fixed icon sizes, min-heights) so nothing shifts.

### App page (`app.html`, `app-page.js`)

- Head panel: the big icon (`width`/`height` set, `alt=""` since the name is next to it), name, "Alternative to <app>", status tag.
- Get button, OS-aware: the visitor's OS and chip come from `detectPlatform`, the primary builds from `pickPrimaryDownloads`.
  - One primary build: a primary link "Get" with an `aria-label` naming the build ("Download for macOS (Apple Silicon)").
  - macOS with unknown chip: two primary links, "Get for Apple Silicon" and "Get for Intel".
  - No match (unknown OS, mobile, or no build for it): a "Get" button that opens the menu below.
  - No downloads at all (placeholder): a disabled "No download yet" button, and no menu.
- "Other platforms" menu: a disclosure button (`aria-expanded`, `aria-controls`) opening a glass list of every download, labelled by `downloadLabel`. Escape closes it and returns focus; it is reachable and usable by keyboard only.
- Stats row, all from the catalogue: Status; Version (parsed from download file names, else "Not released"); Platforms (names from `platforms`, else "None yet"); Category; Licence/Credit (the credit's project and licence, else "Independent build"); Source (link to `source`, else "Not published"). Nothing else: no ratings, reviews, download counts, sizes or dates.
- Description: the summary and the existing credit line.
- The bug and feature tabs, the form, its fields, limits and messages, and the reports list stay as they are, restyled only.
- Unknown slug: "App not found" with a link back to Discover, inside the shell.

### Requests, How it works, 404

- Same shell; content restyled into glass panels. The request form's fields, `minlength`/`maxlength`, checkboxes, hints, vote buttons and `requests.js` logic stay as they are. `firestore.rules` and `backend.js` `LIMITS` do not change.
- `404.html` gets the full head (viewport, icon, stylesheet), the shell and a "Not found" panel with a link back to Discover.

### Pure functions (new `public/js/logic.js`, no DOM, imported by pages and by Node tests)

- `detectPlatform({ userAgent, platform, uaPlatform, architecture })` returns `{ os, arch }`: `os` is `macos`, `windows`, `linux` or `null` (iPhone, iPad and Android count as `null`; Android is checked before Linux); `arch` is `arm64`, `x86_64` or `null`. On macOS the chip is known only from the high-entropy `architecture` hint (`arm` or `x86`); the user agent string alone gives `null`.
- `downloadArch(download)` returns `arm64`, `x86_64` or `null` from the file name (the rule `downloadLabel` uses today; `downloadLabel` calls it and keeps its exact output).
- `pickPrimaryDownloads(downloads, { os, arch })` returns the builds for that OS; for macOS with a known chip only the matching build when one exists, otherwise all macOS builds; `[]` when the OS is `null` or has no build.
- `parseVersion(fileNameOrUrl)` returns the first `X.Y.Z` (with an optional pre-release suffix) found as its own dash- or v-separated part of the file name, else `null`. `appVersion(app)` returns the version of the first download that has one, else `null`.
- `filterApps(apps, { query, category })` filters by case-insensitive substring of `name` or `summary`, and by exact category when given.
- `categoriesOf(apps)` returns the sorted unique non-empty categories.
- `pickFeatured(apps)` as described under Discover.
- `iconFor(slug)` returns `/brand/icons/<slug>.svg` for slugs in an exported `ICON_SLUGS` list, else `/brand/icons/fallback.svg`.
- `isChromium(brands)` returns true when `navigator.userAgentData.brands` names Chromium.

`catalog.js` keeps `loadCatalog`, `el`, `statusTag`, `creditLine` and `downloadLabel`; `appCard` is replaced by tile and featured-card builders. All visitor text and catalogue text is set with `textContent` (through `el`), never `innerHTML`.

### Artwork (all under `public/brand/`, all hand-written SVG)

- `public/brand/wallpaper.svg`: procedural weathered rusted steel, built from SVG filters (`feTurbulence` noise layers, `feColorMatrix` mapped to the palette, a few soft pits and streaks). No embedded raster, no external references. Used as a fixed full-viewport background on `body::before`, darkened by a gradient so it stays subtle behind text.
- `public/brand/icons/maccy-alternative.svg` (a clipboard), `public/brand/icons/explain-and-send-screenshots-alternative.svg` (a screen frame with an arrow) and `public/brand/icons/fallback.svg` (Rusty's mark on a plain tile). All are Rusty's own drawings in the palette, on a rounded square; none resembles another app's logo. `example-notes` uses the fallback.

### Design note

- Palette (dark only, `color-scheme: dark`): iron `#1a0d08` (page base), dark oxide `#3b1a0e` (solid panel fallback), rust brown `#5a2612` (borders, pressed), rust `#7a3416` (tags), burnt orange `#9c4a1f` (hover), oxide orange `#b8642c` (accent: icons, selected item marker), pale scale `#c9a58a` (muted text, links, focus ring). Body text is a warm off-white (`#f3e9e1`). The primary button uses a lighter accent fill (`#c8763a`) with iron text, which reaches about 5.5:1; every text pair must meet WCAG AA (4.5:1, 3:1 for large text).
- Glass recipe: fill `rgb(59 26 14 / 0.55)` (dark oxide, translucent); `backdrop-filter: blur(24px) saturate(140%)` with the `-webkit-` prefix; a 1px border `rgb(201 165 138 / 0.18)`; a top inner highlight `inset 0 1px 0 rgb(255 255 255 / 0.10)`; a soft shadow `0 12px 32px rgb(0 0 0 / 0.35)`; radii 24px for large panels (sidebar, featured card, head panel), 16px for tiles and menus, 12px for buttons and fields. Where `backdrop-filter` is not supported, the fill becomes solid dark oxide at 0.92 opacity.
- Refraction: on Chromium only (`isChromium`), `shell.js` adds an inline SVG filter (`feTurbulence` plus `feDisplacementMap`, small scale) and a `refract` class on `<html>`; large panels then add `url(#rusty-refract)` to their `backdrop-filter`. Other browsers get the plain blur.
- Reduced transparency: under `prefers-reduced-transparency: reduce`, panels use the solid dark-oxide fill, no blur, no refraction, and the wallpaper is dimmed further.
- Reduced motion: under `prefers-reduced-motion: reduce`, transitions and animations are off (menu and hover changes are instant).
- Type: system fonts only (`system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`), no web fonts.
- Components: sidebar and top bar, nav item, search field, featured card, app tile, status and category tags, Get button and Other platforms menu, stats row, glass panel, form fields, notice, footer. Focus ring: 2px solid pale scale with a 2px offset on every interactive element.
- Layout: content max width about 1100px; tiles in `repeat(auto-fill, minmax(220px, 1fr))`; at 360px everything fits one column with no horizontal scrolling (long names and URLs wrap).

## Decisions

- The checkout already implements most of this spec, so the build step works as a check-and-fix pass: it confirms each part below against the code and the tests, fixes only what differs, and leaves matching code alone. Rewriting it from scratch would put working behaviour at risk for no gain.
- Pure logic goes in a new `public/js/logic.js` with no DOM use, so Node tests can import it without a browser (as `tests/catalog.test.mjs` already imports `catalog.js`).
- Sidebar categories are static HTML checked by a test rather than injected at runtime, to keep the layout from shifting.
- The Get button and the Other platforms menu together list every download; the menu always lists all of them (including the primary), so the criterion is met by the menu alone.
- On macOS the chip comes only from the high-entropy client hint; Safari and Firefox report Intel for every Mac, so an unknown chip shows both builds rather than guessing.
- Version is shown from the file names because the catalogue has no version field; the catalogue schema and `checkCatalog` stay unchanged (no icon or version field added).
- Licence/Credit shows the credited project and its licence; with no credit it says "Independent build". Assumption: Rusty's own licence for each rewrite is not catalogue data, so it is not shown.
- Assumption: "the existing header text stays" means the brand name stays and the nav moves into the sidebar with the labels the brief names; the footer disclaimer stays word for word.
- The light scheme is removed, as the requester chose.
- Breakpoint 800px: the sidebar (about 240px) plus a two-tile grid fits above it.
- The placeholder entry stays visible on Discover with its placeholder tag; hiding it would change catalogue behaviour the brief did not ask to change.

## Out of scope

- No ratings, reviews, charts, accounts, download counts, screenshots or invented numbers.
- No light theme and no theme switch.
- No change to `apps.json` content or schema, `firestore.rules`, `firestore.indexes.json`, `backend.js` limits, the intake bridge or the workflows.
- No build step, bundler, web font or runtime dependency.
- No signed builds and no change to the rewrites.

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

These suites already exist: `tests/site.test.mjs`, `tests/shell.test.mjs`, `tests/home*.test.mjs` and `tests/app-page*.test.mjs` (Node test runner, no dependencies), plus the older suites. The build step extends them where a point below is not yet covered:

- Shell: for each of the five HTML files, assert the sidebar nav with `aria-label="Main"`, the menu button with `aria-label`, `aria-expanded` and `aria-controls`, the `shell.js` script, the stylesheet, the new banner text (404 excepted if it has no banner; it must have the shell) and the unchanged footer disclaimer. Assert the sidebar category links equal `categoriesOf(apps)`.
- Artwork: `public/brand/wallpaper.svg` and `public/brand/icons/fallback.svg` exist; every slug in `ICON_SLUGS` has `public/brand/icons/<slug>.svg`; every file under `public/brand/` is `.svg`; no SVG there contains `<image` or an `href` to `http`. `iconFor('no-such-app')` returns the fallback path. The existing `checkTree` guardrail still passes.
- Logic: `detectPlatform` cases for macOS (with `arm`, `x86` and no hint), Windows, Linux, Android, iPhone and empty input; `pickPrimaryDownloads` on the Maccy alternative's downloads for macOS arm64, macOS x86_64, macOS unknown (both builds), Windows, Linux and `null` (empty); `parseVersion` on both apps' file names (`0.1.0`), a pre-release name and a name without a version (`null`); `filterApps` by name, by summary, case and spaces, category, and empty query; `pickFeatured`; `downloadLabel` output unchanged (existing test).
- App page stats: a test on the stats builder's data function (pure, in `logic.js`, e.g. `appStats(app)`) asserting exactly the six labels and catalogue-derived values for a beta entry and the placeholder.
- Intake unchanged: assert `requests.html` and `app.html` keep their form field names and `minlength`/`maxlength` values; `git diff main -- firestore.rules` is empty (reviewer check; the build must not touch the file).
- No build, no dependency: assert `package.json` has no `dependencies` or `devDependencies` and no `build` script.
- Dark only, reduced transparency and motion: assert `styles.css` has `color-scheme: dark`, no `prefers-color-scheme` block, and contains `prefers-reduced-transparency` and `prefers-reduced-motion` blocks; confirm by hand in DevTools rendering emulation.
- 360px, focus rings, menu keyboard use: manual check in a browser at 360px wide on each page (no horizontal scrollbar), tabbing through each page, and opening and closing both menus with the keyboard. Record the result in the pull request.
- `npm test` passes.

## Risks

- Large `feTurbulence` wallpapers and backdrop blur can be slow on weak GPUs; keep the wallpaper filter small (low octaves) and fixed, and check scrolling on a long page.
- Glass over a busy wallpaper can drop text contrast; reviewers should check body and muted text on the lightest wallpaper areas.
- `backdrop-filter: url()` refraction is Chromium-only and can blur oddly at panel edges; it must stay behind the `refract` class.
- The banned phrase check covers the whole repo, including this spec and code comments: writing "a desktop app marketplace" is fine, writing the vendor's term is not.
- The `downloadLabel` refactor must keep its exact strings (existing test).
- Static category links in five pages can drift from `apps.json`; the test catches it.
- The 404 page is served for any path depth, so every asset and link in it must be absolute.
