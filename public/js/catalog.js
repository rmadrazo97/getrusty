// The catalogue is a static file in the repo (public/catalog/apps.json), changed by pull request.

export async function loadCatalog() {
  const res = await fetch('/catalog/apps.json', { cache: 'no-cache' });
  if (!res.ok) throw new Error('Could not load the catalogue');
  const data = await res.json();
  return data.apps;
}

export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === null || v === undefined || v === false) continue;
    if (k === 'class') node.className = v;
    else node.setAttribute(k, v === true ? '' : v);
  }
  for (const child of children.flat()) {
    if (child === null || child === undefined || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

export function statusTag(status) {
  const labels = { placeholder: 'Placeholder', planned: 'Planned', beta: 'Beta', stable: 'Stable' };
  return el('span', { class: `tag ${status === 'placeholder' ? 'placeholder' : ''}` }, labels[status] ?? status);
}

export function appCard(app) {
  const download = app.downloads.length
    ? app.downloads.map((d) => el('a', { class: 'btn primary', href: d.url, rel: 'noopener' }, `Download for ${d.platform}`))
    : el('button', { class: 'btn', disabled: true, title: 'Not built yet' }, 'No download yet');
  return el(
    'article',
    { class: 'card' },
    el('div', {}, statusTag(app.status), app.category ? el('span', { class: 'tag' }, app.category) : null),
    el('h3', {}, app.name),
    el('p', { class: 'alt' }, `Alternative to ${app.alternativeTo}`),
    el('p', {}, app.summary),
    el(
      'div',
      { class: 'actions' },
      download,
      el('a', { class: 'btn', href: `/app.html?app=${encodeURIComponent(app.slug)}` }, 'Report a bug or request a feature'),
    ),
  );
}
