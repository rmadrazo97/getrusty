# Rewrites

Each Rust rewrite lives in its own folder here, `rewrites/<slug>/`, with the same slug as its catalogue entry in `public/catalog/apps.json`. None exists yet.

A rewrite starts as an accepted app request in the factory (a Spec or Program route). When it ships, its catalogue entry moves from `placeholder` or `planned` to `beta`, and its `downloads` list GitHub Releases assets.

Open question for the owner: GitHub Releases of a private repository cannot be downloaded by the public. Releases need a public repository (for example one public repository per rewrite, or a public `getrusty-releases` repository).
