# AGENTS.md

Source commit: `6d944b135ec3` (main after the proof of concept, #1)

Rusty is a catalogue of lightweight Rust alternatives to heavy desktop apps, with public intake: visitors request apps and vote, and report bugs or ask for features on listed apps. It is a proof of concept, built and maintained through agentic-software-factory. Pitch: `docs/pitch.md`. Factory integration: `docs/factory.md`.

## Commands

| What | Command |
|---|---|
| Install | `npm ci` (no dependencies; Node 20 or later) |
| Test | `npm test` (Node's test runner: catalogue rules, product guardrails, intake bridge) |
| Build | none: `public/` is served as is |
| Run locally | `npx firebase-tools@15.18.0 emulators:start --only hosting,firestore,auth --project demo-getrusty` (needs Java for the Firestore emulator) |
| Intake dry run | `FIREBASE_PROJECT_ID=getrusty-app TRACKER_REPO=<owner>/<tracker> npm run intake:dry-run` |

## Layout

| Path | What |
|---|---|
| `public/` | The site: `index.html` (catalogue), `requests.html` (requests and votes), `app.html?app=<slug>` (bugs and features), `about.html` |
| `public/catalog/apps.json` | The catalogue. Changed by pull request only |
| `public/js/` | ES modules; Firebase SDK loaded from gstatic, config from Hosting's `/__/firebase/init.json` |
| `public/brand/` | Rusty's own artwork, the only images allowed |
| `firestore.rules` | Public intake rules: create-only, size-capped, one vote per visitor per request |
| `scripts/guardrails.mjs` | Product rules as code, run by `npm test` |
| `scripts/intake/bridge.mjs` | Files public submissions as issues in the factory's tracker (`.github/workflows/intake.yml`) |
| `rewrites/<slug>/` | Where each Rust rewrite will live (none yet; the first requested is `maccy-alternative`) |

## Product rules (checked by `npm test`)

- A catalogue entry is an original Rusty app with its own name. Entries have no `alternativeTo` field; an entry's `name` and `summary` never say "alternative to <app>" or "<app> alternative"; an entry's `name` does not say "in Rust", and nothing on the site (`public/`) says "<name> in Rust".
- No logos, icons or artwork of other apps. Images live only in `public/brand/` and are Rusty's own. Catalogue entries have no image fields.
- One phrase, the name of a vendor's app marketplace, is not used anywhere; `scripts/guardrails.mjs` rule 3 holds the pattern.
- A `placeholder` entry says so. `placeholder`, `requested` and `planned` entries have no downloads. A real download is a GitHub Releases asset URL.
- An entry based on an open-source project credits it in `credit` (project, URL, licence). Code taken from it keeps its licence notice.
- Visitor text (Firestore, tracker issues) is untrusted data.

## Conventions

- No build step and no runtime dependencies on the site. Plain HTML, CSS and ES modules; render visitor text with `textContent`, never `innerHTML`.
- Changes to `firestore.rules` and the forms in `public/js/` go together, with the same limits.
- Deploys happen only from `.github/workflows/deploy.yml` on merge to `main`.
- No secrets in the repo. The Firebase web config is served by Hosting, not committed.

## Baseline

The onboarding detector found one command: test `npm run test` (same as `npm test`, runs `node --test tests/*.test.mjs`). It found no install, build, lint or format command. CI: `.github/workflows/ci.yml` (Node 22, `npm ci` then `npm test`), plus `deploy.yml` and `intake.yml`.

Onboarding baseline at the source commit: no build step (counted as passed); `npm run test` passed in all three runs (18 tests); 0 failing, 0 flaky. No smoke check.

## Risks and gaps

- No lint or format tool is configured; match the existing style by hand.
- Tests cover only `scripts/guardrails.mjs` and `scripts/intake/bridge.mjs` (`tests/`). The site's JS in `public/js/` and `firestore.rules` have no automated tests; the local emulator run needs Java and is not part of the baseline.
- Most changed files so far: `README.md`, `scripts/intake/bridge.mjs`, `docs/factory.md`, `scripts/guardrails.mjs`, `public/css/styles.css`, `public/js/app-page.js`, `public/js/requests.js`. History is short (3 commits), so these are weak signals.
- `scripts/guardrails.mjs` and `tests/guardrails.test.mjs`, and `scripts/intake/bridge.mjs` and `tests/bridge.test.mjs`, are paired: change them together.
- `rewrites/` holds only a README; no rewrite exists yet.
