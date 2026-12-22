# ADR 0006: Calm UI and generated colors

## Status

Accepted, 2026-12-18. Supersedes the design part of ADR 0004.

## Context

After v0.2.0 the user found the UI too busy ("nobody finds their way around") and the "ink & kaya" palette (dark brown, gold, a serif display face, uppercase eyebrows) looked generic. They asked for "less is more", clearly grouped menus, and colors that come from an algorithm with a random generator: harmonious, refined, not flashy. A full rewrite of the frontend was allowed. The inventory of every element was in `docs/UI_INVENTORY.md`; `docs/UI_STRUCTURE.md` replaced it.

## Decision

**Colors are generated** (`ui/src/lib/theme/palette.ts`). A seed drives a small PRNG (mulberry32). The randomness only chooses where in color space the theme sits; fixed rules keep every result usable:

- Work in OKLCH, so equal lightness steps look equal. Out-of-gamut colors lose chroma, never get clipped.
- One base hue tints every neutral surface very lightly (chroma ≤ 0.02; less on light grounds).
- The accent sits on a harmony to the base hue (analogous, split-complementary, complementary or triad) and stays muted (chroma 0.05–0.10). Filled buttons use a dusty mid tone, not the bright text accent.
- Grade colors keep their meaning (blue brilliant … red blunder) but are pulled 8–20 % toward the base hue and share one chroma, so they belong to the same family. Their lightness also differs, so they are not told apart by hue alone.
- Text, accents and grade colors are moved in lightness until they meet WCAG contrast (text 4.5:1, markers 3:1).

The same seed gives a light and a dark theme; the app follows the OS unless the user picks one. Settings → Appearance can shuffle the seed or go back to the default (seed 3, chosen by eye from a rendered sheet of 40). A test checks contrast for 400 seeds in both modes. The theme is written into CSS custom properties at start; `app.css` only holds the default as fallback.

**Grade colors follow the theme.** A cue's `color` may be `auto` (the presets use it). A hex color in `feedback.toml` is kept as the user's choice. When a config is loaded, the six built-in colors of 0.2 and earlier turn into `auto`, because they were defaults, not choices.

**Less UI.**

- One typeface (Inter), five sizes, flat surfaces, no gradients, glows, gold, uppercase labels or serif display type.
- The play screen keeps the players, the last move's grade, Pass / Undo / Resign and New game. Everything else is in a ☰ menu (New game, Review this game, Open SGF file, Settings) or gone. Resigning asks first; the end of a game shows a result card; a KataGo pass is spelled out.
- One settings dialog with four sections (Feedback, Sound, Appearance, Engine) replaces the feedback settings, the sound menu and the engine dialog. Each section shows the common choices; the rest is under "Advanced". Changes are saved at once.
- UI-only preferences (theme seed, light/dark, win-chance bar, analysis depth) live in `localStorage`, not in `feedback.toml`.

## Consequences

- `@fontsource/cormorant-garamond` and the 気合 logo component are removed.
- Switching a preset keeps the sound set, the volume and mute.
- Screenshots no longer show one fixed palette; documentation should not promise specific colors.
