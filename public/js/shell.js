// The page shell, loaded by every page: the narrow-screen menu button, and light refraction on the
// large glass panels in Chromium. Nothing else lives here.
import { isChromium } from './logic.js';

const sidebar = document.getElementById('sidebar');
const button = sidebar?.querySelector('.menu-btn');
const menu = document.getElementById(button?.getAttribute('aria-controls') ?? '');

function setOpen(open) {
  sidebar.classList.toggle('open', open);
  button.setAttribute('aria-expanded', String(open));
}

if (sidebar && button && menu) {
  // A native button: Enter and Space already click it.
  button.addEventListener('click', () => setOpen(button.getAttribute('aria-expanded') !== 'true'));
  sidebar.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || button.getAttribute('aria-expanded') !== 'true') return;
    setOpen(false);
    button.focus();
  });
  menu.addEventListener('click', (event) => {
    if (event.target.closest('a')) setOpen(false);
  });
  // Back to the wide layout: the menu is always shown there, so drop the open state.
  matchMedia('(min-width: 800px)').addEventListener('change', (event) => {
    if (event.matches) setOpen(false);
  });
}

const SVG = 'http://www.w3.org/2000/svg';

function svg(tag, attrs, ...children) {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  node.append(...children);
  return node;
}

if (isChromium(navigator.userAgentData?.brands) && !matchMedia('(prefers-reduced-transparency: reduce)').matches) {
  const filter = svg(
    'filter',
    { id: 'rusty-refract', x: '0', y: '0', width: '100%', height: '100%', 'color-interpolation-filters': 'sRGB' },
    svg('feTurbulence', { type: 'fractalNoise', baseFrequency: '0.008 0.012', numOctaves: '2', seed: '3', result: 'noise' }),
    svg('feDisplacementMap', { in: 'SourceGraphic', in2: 'noise', scale: '14', xChannelSelector: 'R', yChannelSelector: 'G' }),
  );
  const defs = svg('svg', { width: '0', height: '0', 'aria-hidden': 'true', focusable: 'false', class: 'svg-defs' }, svg('defs', {}, filter));
  document.body.append(defs);
  document.documentElement.classList.add('refract');
}
