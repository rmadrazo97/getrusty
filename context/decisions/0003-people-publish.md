# A person decides when a version goes out

Merging a change to an app does not give it to users; a person starts each release.

- A person pushes the tag `<slug>-v<version>`. GitHub then builds the app for all systems and publishes it.
- The site is different: `deploy.yml` publishes it after a merge only when its key is set. Today it is not, so a person deploys the site.
- So an app change and its new download links are two steps. The links come after the release exists.

Sources: `.github/workflows/release.yml`, `.github/workflows/deploy.yml`, `rewrites/README.md`.
