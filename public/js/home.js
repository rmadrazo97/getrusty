// Discover: a hero (the last beta entry, hidden when there is none) and a grid of tiles, filtered by the sidebar search and ?category=.
import { appTile, el, heroCard, loadCatalog } from './catalog.js';
import { categoriesOf, countLabel, filterApps, pickHero } from './logic.js';

const featured = document.getElementById('featured');
const grid = document.getElementById('catalog');
const count = document.getElementById('count');
const title = document.getElementById('grid-title');
const search = document.getElementById('search');
const category = new URLSearchParams(location.search).get('category') ?? '';

if (category) {
  title.textContent = category;
  for (const a of document.querySelectorAll('nav[aria-label="Main"] a')) {
    const here = a.getAttribute('href') === `/?category=${category}`;
    if (here) a.setAttribute('aria-current', 'page');
    else a.removeAttribute('aria-current');
  }
}

function render(apps) {
  const shown = filterApps(apps, { query: search?.value ?? '', category });
  count.textContent = countLabel(shown.length);
  if (shown.length) {
    grid.replaceChildren(...shown.map(appTile));
    return;
  }
  const known = !category || categoriesOf(apps).includes(category);
  grid.replaceChildren(
    el(
      'div',
      { class: 'empty-state glass' },
      el('p', {}, known ? 'No apps match your search.' : 'There is no such category.'),
      el('p', {}, el('a', { href: '/' }, 'Back to Discover')),
    ),
  );
}

try {
  const apps = await loadCatalog();
  const hero = pickHero(apps);
  if (hero) featured.replaceChildren(heroCard(hero));
  else {
    featured.replaceChildren();
    featured.hidden = true;
  }
  render(apps);
  search?.addEventListener('input', () => render(apps));
} catch (e) {
  featured.replaceChildren(el('p', { class: 'notice error' }, e.message));
  grid.replaceChildren();
}
