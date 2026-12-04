# 0008 Visual direction

Status: accepted · Covers: D15

## Decision
A **calm, typographic default**: proportional type, generous spacing, and soft color, leaning toward Catppuccin Frappé. **Every token is themeable**, by me and by extensions.

## Consequences
- Panels, including the terminal, style themselves only through shared tokens.
- Monospace is reserved for code and raw output, not the chrome.

## Feedback log
- **Round 1, 2026-11-02.**
  > "So much of these designs are hard to tell if I like or not because there's just not enough contrast/visual hierarchy."
  - Darker page background, white cards on a shadow with no border, darker text.
  - Larger headings, 14.5–15px body text.
  - Status chips use solid tints.
  - The item waiting on you (a plan before approval, a question) is the one loud element on screen: warm fill, strong border, a primary button. Everything that's handled steps back.
- **Round 1, 2026-11-02: contrast pass rolled back.**
  > "This isn't the contrast I meant. My eyes hurt so bad rn. Lets revisit what I want the colors to look like later."
  - The palette is back to the round-one values. The structural hierarchy stays: type scale, borderless cards, and one highlighted "needs you" item, now softer.
  - **Color is parked.** Revisit it in its own session.
  - Lesson: hierarchy ≠ more contrast. A darker background behind bright white cards hurts. Raise hierarchy through structure and type before touching values.
- **Round 2, 2026-11-03: the palette.**
  > Picked "Latte" after comparing Latte, Paper (warm off-white) and Slate (cool grays) live in light and dark.
  - Mozaic keeps Catppuccin Latte for light and Frappé for dark. Paper and Slate were the calmer alternatives; both stay possible as themes since every token is themeable.
- **M2 feel test, 2026-11-03: dark (Frappé) by default.**
  > "right now everything is in light mode. can it be dark mode please?"
  - The spike defaults to Frappé, using the mock's dark tokens. That covers the terminal's ANSI colors, foreground, background, and cursor, plus a Frappé syntax theme. A ☀/☾ button in the title bar switches to Latte and remembers the choice.
- **Release 1, 2026-11-16: themes are extension data with roles.** D15's "every token is themeable, by you and by extensions" is built: a `[[theme]]` gives a palette (general hue names, not Catppuccin's) and any of 56 roles for each part of Mozaic, each falling back to the palette, plus the terminal's colors (D170). Autumn asked for "more theming colors", then "I want MORE than the catppuccin token set".

