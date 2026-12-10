# Rusty design tokens

The site is dark only: liquid glass over a rust-steel wallpaper. Every colour, radius, spacing step,
shadow and glass value is a custom property on `:root` in `public/css/styles.css`. Component rules use
only these properties: they hold no raw hex or `rgb()` colours and no pixel spacing. `tests/site.test.mjs`
checks that, and that every property listed here exists.

## Colours

| Property | Value | Use |
|---|---|---|
| `--iron` | `#1a0d08` | Page background, text on primary buttons |
| `--oxide` | `#3b1a0e` | Solid panels under reduced transparency |
| `--rust-brown` | `#5a2612` | Pressed buttons |
| `--rust` | `#7a3416` | Status tags |
| `--burnt` | `#9c4a1f` | Palette tone (wallpaper blooms) |
| `--accent` | `#b8642c` | Current nav dot, error and voted borders |
| `--scale` | `#c9a58a` | Links, muted text, focus outline |
| `--text` | `#f3e9e1` | Body text |
| `--muted` | `var(--scale)` | Secondary text |
| `--btn-primary` | `#c8763a` | Primary buttons, Get pill, selected tab |
| `--btn-primary-hover` | `#d8874a` | Primary button hover |
| `--on-primary` | `var(--iron)` | Text on primary buttons and the Get pill |
| `--fill-sunken` | `rgb(26 13 8 / 0.4)` | Buttons, rows inside panels |
| `--fill-input` | `rgb(26 13 8 / 0.6)` | Inputs |
| `--fill-banner` | `rgb(26 13 8 / 0.7)` | Proof-of-concept banner |
| `--fill-hover` | `rgb(156 74 31 / 0.45)` | Hover on buttons, nav items and menu items |
| `--fill-current` | `rgb(90 38 18 / 0.75)` | Current nav item |
| `--fill-tile-hover` | `rgb(90 38 18 / 0.72)` | Tile on hover and focus |
| `--fill-notice` | `rgb(90 38 18 / 0.7)` | Notices |
| `--fill-error` | `rgb(122 52 22 / 0.55)` | Error notices |
| `--fill-pill` | `rgb(26 13 8 / 0.55)` | View pill, category tag |
| `--line` | `rgb(201 165 138 / 0.18)` | Hairlines and plain borders |
| `--line-accent` | `rgb(184 100 44 / 0.45)` | Banner border |
| `--dot` | `rgb(201 165 138 / 0.35)` | Nav dots |
| `--dot-ring` | `rgb(184 100 44 / 0.3)` | Ring round the current nav dot |
| `--placeholder-text` | `rgb(201 165 138 / 0.8)` | Input placeholders |

## Glass

| Property | Value |
|---|---|
| `--glass-fill` | `rgb(59 26 14 / 0.68)`: translucent dark rust |
| `--glass-solid` | `rgb(59 26 14 / 0.94)`: fallback where `backdrop-filter` is unsupported |
| `--glass-blur` | `blur(28px) saturate(160%)` |
| `--glass-highlight` | `inset 0 1px 0 rgb(255 241 230 / 0.16)`: the 1px top inner highlight |
| `--glass-edge` | 135° gradient from `rgb(243 233 225 / 0.42)` (top left) to `rgb(201 165 138 / 0.05)`: the border |
| `--glass-border` | `var(--line)`: the plain border used when masks are unsupported |
| `--glass-shadow` | `var(--glass-highlight), var(--shadow-panel)` |
| `--mask-solid` | `linear-gradient(#000 0 0)`: the mask that cuts the edge gradient to a 1px ring |

The gradient border is a `::before` ring masked to `--hairline` (1px), drawn only where
`mask-composite` is supported; elsewhere the panel keeps a plain `--glass-border`. Where
`backdrop-filter` is unsupported, panels use `--glass-solid`. Under `prefers-reduced-transparency`
panels are solid `--oxide`.

Contrast: `--text` and `--muted` on `--glass-fill`, laid over the brightest wallpaper tone
(`--accent`), stay at or above 4.5:1 (WCAG AA). A test computes this.

## Shadows and glows

| Property | Value |
|---|---|
| `--shadow-panel` | `0 12px 32px rgb(0 0 0 / 0.35)` |
| `--shadow-lift` | `0 16px 40px rgb(0 0 0 / 0.45)`: tile on hover and focus |
| `--icon-shadow` | `drop-shadow(0 4px 12px rgb(0 0 0 / 0.4))` |
| `--icon-glow` | `drop-shadow(0 0 20px rgb(200 118 58 / 0.55)) drop-shadow(0 8px 24px rgb(0 0 0 / 0.45))`: 128px hero and app-page icons |
| `--focus-ring` | `0 0 0 3px var(--dot-ring)` |

## Wallpaper

| Property | Value |
|---|---|
| `--vignette` | Radial gradient, clear in the middle, `rgb(10 5 3 / 0.82)` at the edges |
| `--scrim` | `rgb(20 10 6 / 0.62)`: soft patch behind text that sits on the wallpaper (page title, lede, section heads, footer) |
| `--scrim-feather` | `0 0 24px 12px var(--scrim)`: feathers the scrim's edges |
| `--scrim-solid` | `0 0 0 8px var(--iron)`: the solid scrim under reduced transparency |

`public/brand/wallpaper.svg` is a weathered steel plate: oxide blooms in the palette tones, dark
pitting, pale flecks and a faint seam with a rivet row. Every `feTurbulence` uses `numOctaves` 3 or
fewer and an even `baseFrequency` (no stretched noise, so no vertical streaks). The page shows it at
full strength, under `--vignette` only: there is no flat full-page darkening.

## Radii

| Property | Value | Use |
|---|---|---|
| `--r-sm` | `8px` | Menu items |
| `--r-md` | `12px` | Buttons, inputs, small glass, banner, notices |
| `--r-lg` | `20px` | Large glass (sidebar, hero, app head) |
| `--r-pill` | `999px` | Tags, pills, dots |

## Spacing (4pt grid)

| Property | Value |
|---|---|
| `--s-1` | `4px` |
| `--s-2` | `8px` |
| `--s-3` | `12px` |
| `--s-4` | `16px` |
| `--s-5` | `20px` |
| `--s-6` | `24px` |
| `--s-8` | `32px` |
| `--s-10` | `40px` |
| `--hairline` | `1px` (borders only) |

## Sizes and motion

| Property | Value |
|---|---|
| `--target` | `44px`: minimum height and width of buttons, nav items, inputs and menu items |
| `--measure` | `65ch`: maximum width of running text |
| `--ease` | `160ms ease` |
| `--lift` | `150ms ease`: the 2px tile lift, off under `prefers-reduced-motion` |

## Type

- App page name: 40px, weight 700. Stat values: 20px, weight 600.
- Hero name: 32px, weight 700 (28px on phones).
- System font stack only; no web fonts.

## Layout rules

- Discover hero: the last `beta` entry in catalogue order (`pickHero`), with a 128px glowing icon, a
  large blurred copy of the icon as art, the name, a tagline, Get and a status badge. No beta entry:
  the hero is hidden and only the tiles show.
- Tiles: `repeat(auto-fill, minmax(260px, 1fr))` with equal row heights; 64px icon, name, tagline (the
  summary's first sentence, `tagline`, clamped to 2 lines), category, status and a pill: Get for
  betas, View otherwise (`tilePill`).
- App page: Get, with the detected platform under it (`platformLabel`), and Other platforms as a small
  glass menu.
- Phones (430px and narrower): full-width Get, one column of tiles, no horizontal scroll.
