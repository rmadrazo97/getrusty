// Old catalogue slugs and the slugs that replaced them. The app page sends a visitor who opens
// an old address to the new one with location.replace, so the old address leaves no history entry.
export const SLUG_REDIRECTS = Object.freeze({
  'maccy-alternative': 'patina',
  'explain-and-send-screenshots-alternative': 'rusty-shot',
});

/** The app page address to send `slug` to, or null when the slug has not moved. */
export function redirectFor(slug) {
  const to = Object.hasOwn(SLUG_REDIRECTS, slug) ? SLUG_REDIRECTS[slug] : null;
  return to ? `/app.html?app=${encodeURIComponent(to)}` : null;
}
