# Gainsmith brand

The logo is the **Plate Hammer**: a smith's hammer whose head is three bumper plates on a barbell sleeve. The red plate is the striking face, and three sparks fly off it. "Forging gains."

Design source: Doop canvas "Gym Tracker", page "Brand · Logo", frame "Logo · Final · Plate Hammer".

## Files

### `logo/`

| File | Use |
| --- | --- |
| `gainsmith-mark.svg` / `-dark.svg` | The mark, 48px and up |
| `gainsmith-mark-small.svg` / `-dark.svg` | The mark without sparks, 40px and below |
| `gainsmith-mark-on-plate.svg` | White mark on plate red, for splash screens and marketing |
| `gainsmith-lockup.svg` / `-dark.svg` | Mark and wordmark side by side: headers, the sidebar, emails |
| `gainsmith-lockup-stacked.svg` / `-dark.svg` | Mark above wordmark: auth screens, splash |
| `gainsmith-wordmark.svg` / `-dark.svg` | Wordmark on its own |

`-dark` files are for dark backgrounds. Every SVG is outlined (no font needed), with colours baked in.

### `icons/`

Copy these to the web root (`public/` in the app) when the app exists.

| File | Size | Use |
| --- | --- | --- |
| `favicon.ico` | 16, 32, 48 | Legacy browsers |
| `favicon.svg` | any | Modern browsers; switches colour in dark mode |
| `favicon-16.png`, `-32.png`, `-48.png` | as named | PNG fallbacks |
| `apple-touch-icon.png` | 180 | iOS home screen |
| `icon-192.png`, `icon-512.png` | as named | PWA manifest |
| `icon-maskable-512.png` | 512 | PWA maskable (mark inside the safe zone) |
| `icon-dark-512.png` | 512 | Dark tile, for stores or dark launchers |
| `site.webmanifest` | | PWA manifest using the icons above |

```html
<link rel="icon" href="/favicon.ico" sizes="48x48">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">
```

## Rules

- **Colours.** Ink `#141413` and plate red `#E33A1C` on light backgrounds. Chalk `#F1F1EC` and `#FF5B3D` on dark. These are the `--color-foreground` and `--color-plate` tokens. Red appears only on the striking plate, the sparks and the dot on the i.
- **Size.** Use the small mark at 40px and below; the sparks turn to noise there.
- **Clear space.** Keep at least the width of one bumper plate clear around the mark.
- **Wordmark.** Space Grotesk Bold, tracking −0.04em, all lowercase, with a dotless i and a plate-red spark as its dot. Use the SVG; do not retype it as live text.
- Don't recolour the plates, rotate the mark, or add effects.
