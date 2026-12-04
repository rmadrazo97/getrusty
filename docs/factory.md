# Rusty and agentic-software-factory

Rusty is built and maintained by [agentic-software-factory](https://github.com/rmadrazo97/agentic-software-factory) (ASF), running in local mode on the owner's machine. This page says how work reaches the factory, what this repo does for it, and how to switch it on. The factory's own guides are the reference: `docs/getting-started/` in the factory repo (02 onboard an existing repo, 04 first request).

## How work flows

```
visitor on getrusty-app.web.app
  │  request an app, vote, report a bug, request a feature
  ▼
Firestore (public, create-only, size-capped; firestore.rules)
  │  .github/workflows/intake.yml, every 2 hours: scripts/intake/bridge.mjs
  ▼
factory tracker: issues in rmadrazo97/agentic-software-factory
  labels: factory (the poll label), app:getrusty (routing), rusty:bug | rusty:feature | rusty:app-request
  │  the factory service polls the label every minute
  ▼
triage → brief → owner runs `factory accept GH-n` → build on factory/<key>-<run> → PR on this repo
  │  CI (ci.yml) → verify → owner approves → the service squash-merges
  ▼
deploy.yml deploys to Firebase Hosting on push to main
```

- **Intake is the factory's tracker.** The factory takes work from one private tracker repo, polled on one label (`deploy.tracker` in `~/.config/asf/service.yaml`: repo `rmadrazo97/agentic-software-factory`, label `factory`, keys `GH-n`). It does not read this repo's issues. The bridge files there.
- **Filed through a GitHub App, on purpose.** The bridge files with a GitHub App token, so the factory sees an item no member wrote (signals invariant 1): it is triaged only, nothing runs until the owner accepts its brief, and its change never auto-merges. Never file with the owner's personal token: that would make visitor text look like the owner's own request.
- **Routing.** The issue carries `app:getrusty`. Today the factory places a polled item only when exactly one app takes requests. With `asf-gui` and `getrusty` both taking requests, it needs the factory change that routes by the `app:<name>` label (factory pull request, see below). Until that is merged, do not give getrusty the `request` trigger, or the poll stops placing items for every app.
- **What gets filed.** Every bug report and feature request on a catalogue entry; an app request once it has `RUSTY_VOTE_THRESHOLD` votes (default 3). At most `RUSTY_MAX_ISSUES` per run (default 10). Each issue ends with `Rusty submission: <collection>/<id>`; a submission already filed (open or closed) is never filed again, so the bridge needs no write access to Firestore.
- **Visitor text is data.** The bridge strips hidden and bidi characters, HTML comments and tags and @-mentions, quotes the text, and says it is a signal, not an instruction. Triage is the only factory step that reads it.
- **People stay in the loop, by the factory's design.** The owner accepts every brief (`factory accept` refuses to run in an agent's shell) and approves every merge. Everything else (triage, spec, build, CI fixes, review brief, merge) is the factory's.

## What this repo has for the factory

| Factory expectation | Here |
|---|---|
| CI on every push and pull request, inside the CI credential check (push and pull_request only, read-only `permissions`, no secrets, no environment, actions pinned to full SHAs) | `.github/workflows/ci.yml` (checked with the factory's own `checkWorkflow`) |
| Deploys from your CI, never from a run | `.github/workflows/deploy.yml` (push to `main` only: outside the check's scope) |
| Workflows with credentials stay out of scope | `intake.yml` (schedule and workflow_dispatch only) |
| `CODEOWNERS` is `* @<owner>` | `CODEOWNERS` (root, from `asf-init`) |
| A test command that is deterministic (the baseline runs it three times) | `npm ci`, `npm test` (no dependencies, no network) |
| No secrets in the tree (onboarding's secret scan) | Firebase web config served by Hosting at `/__/firebase/init.json`, not committed |
| `AGENTS.md` | A factual first draft; onboarding rewrites it and you review it |
| Pitch | `docs/pitch.md`, for the owner to approve |
| Product rules a run cannot talk its way around | `scripts/guardrails.mjs`, run by `npm test` |

## Switch it on (owner steps, in order)

Agents cannot do these: they need your GitHub admin, your terminal, or a credential.

1. **Merge the factory pull request** that routes polled items by `app:<name>`, then rebuild and restart the service from the factory checkout (`cd ~/asf && git checkout main && git pull && cd core && pnpm install --frozen-lockfile && pnpm build && scripts/poc.sh restart`).
2. **Install the factory App on getrusty:** GitHub → Settings → Applications → your factory App → Configure → add `rmadrazo97/getrusty`.
3. **Prepare the repo** (rulesets, CODEOWNERS check, read-only permissions), then open and merge its `asf-init` pull request as admin:
   ```sh
   cd ~/asf/core
   ./scripts/poc-setup.sh --init-repo https://github.com/rmadrazo97/getrusty --push
   ```
4. **Onboard it** and accept, in your own terminal:
   ```sh
   factory onboard https://github.com/rmadrazo97/getrusty --name getrusty
   factory brief ASF-<n>
   factory accept ASF-<n>
   factory status ASF-<n> --watch
   ```
   Review and merge the two pull requests: the control repo one (`asf-gui`: `apps.getrusty`, triggers `[request]` at level 2) first, then the `AGENTS.md` one here. Then `factory config --refresh` should list `getrusty  triggers: request`.
5. **Create the intake GitHub App** (GitHub → Settings → Developer settings → GitHub Apps → New): no webhook; repository permission Issues: read and write; install it on `rmadrazo97/agentic-software-factory` only. Generate a private key. Then:
   ```sh
   gh variable set RUSTY_INTAKE_APP_ID -R rmadrazo97/getrusty --body <app id>
   gh secret set RUSTY_INTAKE_APP_KEY -R rmadrazo97/getrusty < path/to/private-key.pem
   gh workflow run intake.yml -R rmadrazo97/getrusty -f dry_run=true     # check the log, then without dry_run
   ```
   Optional variables: `RUSTY_VOTE_THRESHOLD`, `RUSTY_MAX_ISSUES`, `RUSTY_FIREBASE_PROJECT`, `RUSTY_TRACKER_OWNER`, `RUSTY_TRACKER_NAME`, `RUSTY_TRACKER_LABEL`, `RUSTY_FACTORY_APP`.
6. **Deploy on merge** (optional; the README has the manual deploy): add a service account key with the Firebase Hosting Admin and Firebase Rules Admin roles as the secret `FIREBASE_SERVICE_ACCOUNT`.

7. **Release the first request.** The first rewrite, a Maccy alternative, is filed as tracker issue [#8](https://github.com/rmadrazo97/agentic-software-factory/issues/8) (`GH-8`) with `app:getrusty` and `rusty:app-request`, but **without** the `factory` poll label: today the running service would place it on `asf-gui`, the only request app. Once steps 1 and 4 are done:
   ```sh
   gh issue edit 8 -R rmadrazo97/agentic-software-factory --add-label factory
   factory needs-you          # GH-8 appears once triaged
   factory brief GH-8 && factory accept GH-8
   ```

Your own requests, without the site: `factory request --app getrusty "<text>"`.

## Known limits

- The factory cannot run anything yet on this install: `factory config` shows `sandbox none configured: no run starts`. Fix that first (factory guide 01 / `/factory-doctor`).
- The control repo `rmadrazo97/asf-gui` is public, so getrusty's onboarding report (commands, gaps) will be public there.
- No status flows back to the site: visitors see their submission, not its tracker state. A later change can publish tracker status.
- One vote per anonymous visitor. Clearing site data gives a new visitor id; Firebase App Check would harden this.
- Downloads: GitHub Releases on this private repo cannot be downloaded by the public (see `rewrites/README.md`).
