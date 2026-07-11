# espdisplay Design System

Design tokens and UI patterns for **176×220** portrait dashboards on ILI9225 panels.

**Default theme:** `hearth` — warm, low-contrast, comfortable for 24/7 displays.

## Principles

1. **Semantic tokens** — apps use names (`text_primary`, `accent`), not raw hex.
2. **Declarative layout** — `ui.json` describes structure; Rhai supplies bindings.
3. **Per-app themes** — set `"theme"` in `ui.json` or override per screen later.
4. **Safe margins** — 12px horizontal, 10px vertical; content width 152px.

## Themes

Set in `ui.json`: `"theme": "hearth"` (default).

**Visual editor:** open [`tools/theme-editor.html`](../tools/theme-editor.html) in a browser.

| ID | Mood | Best for |
|----|------|----------|
| `hearth` | Calm, cozy, Kindle-like | **Default** — always-on dashboards |
| `slate` | Serious, VS Code / GitHub | Professional data |
| `paper` | Warm cream e-reader | Daytime, printed feel |
| `forest` | Nature, relaxing | Weather, outdoor |
| `midnight` | Spacecraft, terminal | Night, single accent pop |
| `neon` | Cyberpunk, high contrast | Short demos only — tiring 24/7 |

Aliases: `"dark"` → `slate`, `"pastel"` → `paper`.

### Hearth (default)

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

### Neon

| Token | Hex |
|-------|-----|
| `bg` | `#111111` |
| `surface` | `#1A1A1A` |
| `text_primary` | `#FFFFFF` |
| `accent` | `#00E5FF` |
| `accent_dim` | `#BB86FC` |
| `success` | `#39FF14` |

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

### Text fonts

| Name | Use |
|------|-----|
| `normal8` | Labels |
| `bold12` | Titles |
| `mono20` | Time, large numbers |

## Rhai bindings

Use semantic color tokens in `ctx.set`:

```rust
ctx.set("status_color", "danger");
ctx.set("temp_color", "warning");
```

## App bundle

```
apps/<id>/
  ui.json    # "theme": "hearth"
  app.rhai
```
