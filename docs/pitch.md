# Pitch

Draft from the proof of concept, for the owner to approve or change (template: agentic-software-factory `packs/new-product/skills/new-product/templates/pitch.md`).

- Problem: popular desktop apps built on Electron and similar stacks are heavy and slow; people who want a lighter alternative have nowhere to find one, ask for one, or report problems with one.
- One user: someone on a modest laptop who uses a heavy desktop app every day and wants a lighter alternative.
- Appetite: proof of concept; then one rewrite at a time.
- First slice: a visitor browses the catalogue, requests an app, votes, and reports a bug or asks for a feature on a listed app; each submission reaches the factory's tracker.
- Not in scope: accounts and sign-up, payments, comments, ranking beyond vote counts, any claim that a rewrite exists before it does, other apps' logos or artwork.
- Stack: off-list. Static site (plain HTML, CSS, ES modules) on Firebase Hosting; Firestore for public submissions; Firebase anonymous sign-in for one vote per visitor; GitHub Actions for CI, deploy and the intake bridge. Rewrites: Rust, binaries on GitHub Releases.
- Bought services: none (Firebase Spark plan, GitHub).
- Data region: Firestore default location chosen at project creation (see README).
- Regulated data: no. The forms collect no contact details.
- Mobile app: no.
- Repo: private.
- Monthly hosting ceiling: 0 (Spark plan; no billing account).

Approved by: <owner, date>
