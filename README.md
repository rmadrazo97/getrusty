# Rusty

A store of lightweight Rust alternatives to heavy, slow apps (Electron and the like). Browse the catalogue and download, request new apps and vote, report bugs and request features. Built and maintained autonomously by [agentic-software-factory](https://github.com/rmadrazo97/agentic-software-factory).

**Status: proof of concept, not launched.** Live at **https://getrusty-app.web.app** (Firebase default address until `getrusty.app` is registered). The catalogue holds one requested entry (a Maccy alternative, the first rewrite the owner picked) and one placeholder; no rewrite exists yet.

## What is here

| Path | What |
|---|---|
| `public/` | The static site: catalogue (`index.html`), app requests and votes (`requests.html`), bug reports and feature requests per app (`app.html?app=<slug>`), how it works (`about.html`) |
| `public/catalog/apps.json` | The catalogue, changed by pull request |
| `firestore.rules`, `firestore.indexes.json` | Public intake storage: create-only, size-capped, one vote per anonymous visitor |
| `scripts/intake/bridge.mjs` | Files public submissions as issues in the factory's tracker |
| `scripts/guardrails.mjs` | Product rules as code (run by `npm test`) |
| `.github/workflows/` | `ci.yml` (tests), `intake.yml` (bridge, every 2 hours), `deploy.yml` (Firebase deploy on merge to `main`) |
| `docs/factory.md` | How the factory integration works and how to switch it on |
| `docs/pitch.md` | One-page pitch, for the owner to approve |
| `rewrites/` | Where each Rust rewrite will live |

Stack: plain HTML, CSS and ES modules on Firebase Hosting (Spark plan, no billing); Firestore and Firebase anonymous sign-in for the public forms; no build step and no runtime dependencies. App binaries go on GitHub Releases, never on Firebase.

## Product rules

Checked by `npm test`, so CI fails when one is broken:

- Every entry is an original Rusty app with its own name; no entry is called an alternative to another app.
- No logos or artwork of other apps; the only images are Rusty's own, in `public/brand/`.
- The name of a certain vendor's app marketplace is never used (pattern in `scripts/guardrails.mjs`).
- Placeholders say so and have no downloads; real downloads are GitHub Releases assets.

## Develop

```sh
npm ci
npm test
```

Run the site locally against emulators (needs Java for the Firestore emulator):

```sh
npx firebase-tools@15.18.0 emulators:start --only hosting,firestore,auth --project demo-getrusty
# open http://127.0.0.1:5000
```

## Deploy

Firebase project `getrusty-app` (display name Rusty, Spark plan, no billing account), Hosting site `getrusty-app`, Firestore `(default)` in `nam5`, a web app "Rusty web", and anonymous sign-in enabled. The site ID `getrusty` is reserved by another project, so the default address is `getrusty-app.web.app`.

**Manual deploy**, from a checkout of `main`, signed in to the Firebase CLI with the owner's account:

```sh
npm ci && npm test
npx firebase-tools@15.18.0 login                                    # once, if not signed in
npx firebase-tools@15.18.0 deploy --only auth,firestore,hosting --project getrusty-app
```

Always deploy `firestore` (rules and indexes) together with `hosting`, so the forms and the rules match.

**Deploy on merge** (`.github/workflows/deploy.yml`): skipped until the secret exists. To switch it on:

```sh
gcloud iam service-accounts create rusty-deploy --project getrusty-app --display-name "Rusty deploy"
for role in roles/firebasehosting.admin roles/firebaserules.admin roles/datastore.indexAdmin; do
  gcloud projects add-iam-policy-binding getrusty-app --member "serviceAccount:rusty-deploy@getrusty-app.iam.gserviceaccount.com" --role "$role"
done
gcloud iam service-accounts keys create /tmp/rusty-deploy.json --iam-account rusty-deploy@getrusty-app.iam.gserviceaccount.com
gh secret set FIREBASE_SERVICE_ACCOUNT -R rmadrazo97/getrusty < /tmp/rusty-deploy.json && rm /tmp/rusty-deploy.json
```

**Custom domain**, once `getrusty.app` is bought: Firebase console → Hosting → Add custom domain → `getrusty.app`, then add the DNS records it shows at the registrar. No code change; update the address in this README.

**Starting from scratch** (a new Firebase project; what was run for the POC):

```sh
firebase projects:create <project-id> --display-name "Rusty"
firebase apps:create web "Rusty web" --project <project-id>
gcloud services enable firestore.googleapis.com identitytoolkit.googleapis.com --project <project-id>
firebase firestore:databases:create "(default)" --location=nam5 --project <project-id>
firebase deploy --only auth,firestore,hosting --project <project-id>    # auth enables anonymous sign-in
```

Then set `.firebaserc` and the repository variable `RUSTY_FIREBASE_PROJECT` to the new project ID.

## Maintained by agentic-software-factory

Visitors' requests, votes, bug reports and feature requests flow to the factory automatically; the factory triages them, writes specs and code, and opens pull requests here; the owner accepts each brief and approves each merge (the factory's design). Full details and the owner's switch-on steps: [docs/factory.md](docs/factory.md).

In short:

1. Public submissions land in Firestore.
2. `intake.yml` files each one (app requests once they reach the vote threshold) as an issue in the factory's tracker, `rmadrazo97/agentic-software-factory`, labelled `factory` and `app:getrusty`, through a GitHub App.
3. The factory polls the label, triages, and after `factory accept` builds the change on a `factory/**` branch and opens a pull request here. CI runs, the factory writes a review brief, the owner approves, the service merges, and `deploy.yml` ships it.

To take over with the factory: follow "Switch it on" in [docs/factory.md](docs/factory.md) (merge the factory routing PR, install the factory App, `poc-setup.sh --init-repo`, `factory onboard ... --name getrusty`, `factory accept`, merge the two onboarding PRs, create the intake App), then `factory request --app getrusty "<text>"` for your own requests.
