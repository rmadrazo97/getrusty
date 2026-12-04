import { appCard, el, loadCatalog } from './catalog.js';

const grid = document.getElementById('catalog');
try {
  const apps = await loadCatalog();
  grid.replaceChildren(...apps.map(appCard));
  if (!apps.length) grid.replaceChildren(el('p', { class: 'empty' }, 'Nothing here yet.'));
} catch (e) {
  grid.replaceChildren(el('p', { class: 'notice error' }, e.message));
}
