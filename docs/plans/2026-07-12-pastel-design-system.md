# Warm pastel design system

**Date:** 2026-07-12  
**Status:** Phase 1 implemented (theme tokens + wiring)

## Goal

Replace the dark “hacker dashboard” look with a **minimal shadcn/Vercel-inspired** UI that reads well on backlit ILI9225 panels: warm cream surfaces, soft accents, semantic tokens.

## Aesthetic

- **Default:** light warm pastel (`pastel`)
- **Optional:** `dark` per app via `ui.json`
- **Some widgets** (analog clock, future gauges) may use instrument-style geometry while staying on the pastel palette

## TFT constraints

| Avoid | Use instead |
|-------|-------------|
| `#000` / `#FFF` | `#F7F2EA` bg, `#4A443C` text |
| Neon saturated accents | Dusty coral `#D4846A`, sage `#7BAE7E` |
| Drop shadows | 1px `border` / `border_subtle` |
| Hardcoded hex in Rhai | Semantic tokens (`accent`, `danger`, …) |

Backlit small TFTs wash out pure white and bloom on pure black. Warm mid-tones keep cards readable without glare.

## Token map (shadcn → espdisplay)

| shadcn | Token |
|--------|-------|
| background | `bg` |
| card | `surface` |
| foreground | `text_primary` |
| muted-foreground | `text_secondary` / `text_muted` |
| border | `border` / `border_subtle` |
| primary | `accent` |
| destructive | `danger` |

## Implementation (done)

- `Theme::PASTEL` + `Theme::by_name()` in `src/ui/theme.rs`
- Default theme: `pastel` in `ui.json` serde default
- Renderer respects `ui.theme`
- Boot loader, error screen, blank panels use `Theme::DEFAULT`
- Apps updated to `"theme": "pastel"` and semantic color bindings in Rhai

## Next phases

1. **Motion** — platform tween engine, 12 Hz repaint while animating
2. **Assets** — `image` widget + 16/24px warm icon atlas (PSRAM)
3. **Components** — `hero_metric`, `icon_text`, `gauge` (instrument style where needed)
4. **App polish** — redesign weather/clock layouts using new components

## Reference

Full token table: `docs/design-system.md`
