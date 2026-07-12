# dashdock Design System

Design tokens and UI patterns for **176×220** portrait dashboards on ILI9225 panels, plus the **admin web portal**.

**Default theme:** `neon` — dashdock brand cyber (platform default). For 24/7 always-on use, prefer `hearth` or `paper`.

## Principles

1. **Semantic tokens** — apps use names (`text_primary`, `accent`), not raw hex.
2. **Declarative layout** — `ui.json` describes structure; Rhai supplies bindings.
3. **Per-app themes** — set `"theme"` in `ui.json`; hub admin `change_theme` overrides globally.
4. **Safe margins** — 12px horizontal, 10px vertical; content width 152px.
5. **Two type systems** — Sora on web; classic 8×8 bitmap on TFT (see Typography).

## Brand

| Asset | Path | Use |
|-------|------|-----|
| Portrait logo (wordmark) | `logos/Logo with text square.svg` | Boot loader, provisioning screen |
| Landscape logo | `logos/Logo with text landscape.svg` | Web, docs |
| Icon only | `logos/Logo Only.svg` | Favicon, compact marks |

### Brand colors

| Token | Hex | Use |
|-------|-----|-----|
| `brand_bg` | `#0B0F14` | Logo background, boot loader surface |
| `brand_accent` | `#4DA3FF` | Logo tiles, primary brand accent |

The `neon` theme maps to these brand tokens (`bg`, `accent`). Regenerate the on-device logo with:

```bash
./scripts/gen-assets.sh
```

Output: `assets/logo_portrait.bin` (176×220 RGB565, embedded in firmware).

## Typography

| Surface | Font | Notes |
|---------|------|-------|
| **Admin portal** (`admin/`) | [Sora](https://fonts.google.com/specimen/Sora) | Self-hosted at `admin/public/fonts/Sora-Variable.ttf` |
| **Theme editor** (`tools/theme-editor.html`) | Sora via Google Fonts CDN | |
| **TFT displays** (ESP) | Classic **8×8 bitmap** | Fixed glyph table in `src/ui/font.rs`; `bold12` adds weight at render time; `mono20` is 2× scale |

Sora is geometric and reads well on retina screens. The TFT uses a purpose-built 8×8 bitmap font — rasterized TTF glyphs were too sparse and illegible on the panels.

### TFT font styles (`ui.json`)

| Name | Use |
|------|-----|
| `normal8` | Labels, body |
| `bold12` | Titles |
| `mono20` | Time, large numbers |

Styles are defined in `src/ui/font.rs` — edit the `FONT8X8` table directly if needed.

## Themes

Set in `ui.json`: `"theme": "neon"` (default). Hub admin `change_theme` overrides all screens globally.

**Visual editor:** open [`tools/theme-editor.html`](../tools/theme-editor.html) in a browser.

| ID | Mood | Best for |
|----|------|----------|
| `neon` | dashdock brand cyber | **Default** — demos, short sessions |
| `hearth` | Calm, cozy, Kindle-like | Always-on dashboards |
| `slate` | Serious, VS Code / GitHub | Professional data |
| `paper` | Warm cream e-reader | Daytime, printed feel |
| `forest` | Nature, relaxing | Weather, outdoor |
| `midnight` | Spacecraft, terminal | Night, single accent pop |

Aliases: `"dark"` → `slate`, `"pastel"` → `paper`.

### Neon (brand default)

| Token | Hex |
|-------|-----|
| `bg` | `#0B0F14` |
| `surface` | `#121820` |
| `text_primary` | `#FFFFFF` |
| `accent` | `#4DA3FF` |
| `accent_dim` | `#3878C8` |
| `success` | `#39FF14` |

### Hearth

| Token | Hex |
|-------|-----|
| `bg` | `#22201D` |
| `surface` | `#2D2A27` |
| `border` | `#3A3530` |
| `text_primary` | `#ECE7DF` |
| `text_secondary` | `#AAA49B` |
| `accent` | `#7AA2F7` |
| `success` | `#8FBF87` |
| `warning` | `#D8A657` |
| `danger` | `#D16969` |

### Slate

| Token | Hex |
|-------|-----|
| `bg` | `#202124` |
| `surface` | `#2A2D2F` |
| `text_primary` | `#E8EAED` |
| `text_secondary` | `#B0B3B8` |
| `accent` | `#8AB4F8` |

### Paper

| Token | Hex |
|-------|-----|
| `bg` | `#F2EEDF` |
| `surface` | `#FFFFFF` |
| `text_primary` | `#2D2D2D` |
| `text_secondary` | `#666666` |
| `accent` | `#5C7AEA` |

### Forest

| Token | Hex |
|-------|-----|
| `bg` | `#1E2520` |
| `surface` | `#283129` |
| `text_primary` | `#E5E8E0` |
| `accent` | `#8FAF7C` |
| `warning` | `#C49A5A` |
| `danger` | `#B86B6B` |

### Midnight

| Token | Hex |
|-------|-----|
| `bg` | `#15171A` |
| `surface` | `#20242A` |
| `text_primary` | `#F0F3F5` |
| `accent` | `#58B7FF` |
| `success` | `#4EC28D` |

Full token tables live in `src/ui/theme.rs`.

## Layout (176×220)

```
┌────────────────────────── 176 ──────────────────────────┐
│▓▓ accent bar (2px)                                     │
│  ┌─ panel (bg fill + border) ────────────────────────┐  │
│  │▌ title (bold12, text_primary)                    │  │
│  └──────────────────────────────────────────────────┘  │
│  content…                                                │
│  ▓▓▓▓▓▓▓▓▓░░░░░░░░░░  progress (accent)               │
└─────────────────────────────────────────────────────────┘ 220
```

## Widgets (`ui.json`)

| Type | Purpose |
|------|---------|
| `text` | Label bound to Rhai string |
| `rect` | Solid fill |
| `panel` | Header outline + accent stripe |
| `divider` | 1px rule |
| `progress` | 0–100 bar |
| `analog_clock` | Round face + hands |

## Rhai bindings

Use semantic color tokens in `ctx.set`:

```rust
ctx.set("status_color", "danger");
ctx.set("temp_color", "warning");
```

## App bundle

```
apps/<id>/
  ui.json    # "theme": "neon"
  app.rhai
```

## Asset generation

```bash
./scripts/gen-assets.sh   # fonts + logo + TFT glyph table
./scripts/build.sh        # runs gen-assets, then firmware build
```

| Script | Output |
|--------|--------|
| `tools/gen_logo.py` | `assets/logo_portrait.bin` (RGB565) |
