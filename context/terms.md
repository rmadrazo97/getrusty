# Terms: the words people meet

These are the words you meet when you use Rusty, each explained in plain language. Sources are at the end of each line.

- **App:** a desktop program that Rusty makes. Its code is in `rewrites/`, but it is an original app, not a copy. (`rewrites/rusty-shot/README.md`, `scripts/guardrails.mjs`)
- **Catalogue:** the list of apps on the site. It is one file, changed only by pull request. (`public/catalog/apps.json`)
- **Status:** how far an app is. `beta` and `stable` can have downloads; `placeholder`, `requested` and `planned` can't. (`scripts/guardrails.mjs`)
- **Slug:** the short name in an app's web address and folder, such as `rusty-shot`. (`public/catalog/apps.json`)
- **Request:** a visitor asking for an app that doesn't exist yet. Others can vote for it; with enough votes it is passed on to be planned. (`firestore.rules`, `scripts/intake/bridge.mjs`)
- **Report:** a bug or an idea about one existing app. It needs no votes. (`firestore.rules`, `scripts/intake/bridge.mjs`)
- **Release:** a version people can download, published on GitHub Releases. (`.github/workflows/release.yml`)
