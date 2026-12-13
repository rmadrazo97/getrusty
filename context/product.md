# Product: what Rusty is for, and what to check when it changes

Rusty makes small, fast desktop apps and lets people ask for the next one.

- **Today:** two early betas, Patina (a clipboard manager) and Rusty Shot (screenshots), for macOS, Windows and Linux.
- **How it grows:** visitors request an app and vote, or report a bug or an idea on an existing app. People decide what gets built; agents do the building.

Sources: `public/catalog/apps.json`, `public/about.html`.

## Check this when you change it
- **An app:** it has to keep working on all three systems. Some things differ per system, such as hotkeys and permissions, and its README says which. Sources: `.github/workflows/ci.yml`, `rewrites/patina/README.md`, `rewrites/rusty-shot/README.md`.
- **Patina:** it promises that copied text stays on the person's computer and that the app makes no network connections. Nothing may break that. Source: `rewrites/patina/README.md`.
- **Where an app keeps its data, or its name:** people who update must keep their history and settings. Both apps copy them over from older versions. Sources: `rewrites/patina/README.md`, `rewrites/rusty-shot/README.md`.
- **A download:** the builds are unsigned, so the system warns on first start. The steps in the app's README and the text in the catalogue have to match what people will see. Source: `public/catalog/apps.json`.
- **A form on the site:** the limits in the page and in the database rules must be the same. Sources: `public/js/backend.js`, `firestore.rules`.
