# 0005 Input: mouse-forward, no voice

Status: accepted · Covers: D10, D13

## Decision
- **D10:** **Mouse-forward, keyboard-complete.** Rich, clickable interactions come first, and the keyboard still reaches everything.
  > "Hopefully I use less of my keyboard to get my work done is a big goal. I'm tired of typing all the time."
- **D13:** **Voice is not a core feature.** The API must not stop someone building a voice extension.
  > "I HATE talking."

## Consequences
- Each repeated typed action is a candidate for a button, form, picker, or drag.
- Keyboard shortcuts and the command palette cover the same actions as the mouse.

## Options considered
- Keyboard-first, modal (vim-like), voice-first.

## Feedback log
- **Round 1, 2026-11-02: menus close themselves.**
  > "If I click away from the dropdown, I expect the dropdown to close. I don't want a bunch of 'close' buttons anywhere."
  - **App-wide rule:** clicking outside a menu, popover, picker, or inline confirm closes it, and so does Esc.
  - Cancel and Done buttons are removed from menus and pickers.
- **Round 1, 2026-11-02: submenus.**
  > "I'm imaging submenus here. 'New panel >' and then it would be 'terminal, claude, doc'."
  - Right-click menus support submenus (hover or click to open; they flip left near the screen edge).
  - **Canvas menu:**
    - **New panel ›** Terminal / Claude / Doc
    - **Share existing…** (opens Add panel…)
    - Fit all
    - Normalize sizes
  - **Pool graph menu:**
    - **New panel ›** with each type's sharing policy
    - Fit all
  - Rule: group related creation items under one parent instead of repeating a prefix.
- **Round 1, 2026-11-03: labels and placement.**
  - > "I want this to say 'Include Panel…'"
    - Renamed from Share existing.
  - > "I don't want this button here."
    - The canvas header's Add panel… button is removed. **Include Panel…** opens a picker where you right-clicked, listing panels not yet in this workspace and where each one lives.
  - Fix: menus inside the canvas no longer start a pan when clicked.
- **Round 1, 2026-11-03: command actions appear on hover.**
  > "In general, I only want command-specific options/buttons to show up when I'm hovering over them."
  - **App-wide rule:** buttons that act on one command or panel stay hidden until you hover it or it has keyboard focus. This covers:
    - Rich/Raw, + Thread, Pin, Watch, Send to Claude
    - Re-run failed, Stage all, Change to /finance
    - canvas panel header controls
  - Things that need you stay visible: Claude's questions, attention items, and status chips.
  - On touch screens (no hover), everything stays visible.
- **Round 1, 2026-11-03: pickers keep their place and own the right-click.**
  > "Expanding a category should keep the scroll where it is. If I have the 'include a panel' open, I shouldn't be able to right click to open the menu again."
  - Expanding a section keeps the scroll position. This applies to the picker, Home, and both side rails.
  - While a picker is open, right-clicking doesn't open another menu. Right-clicking outside the picker closes it.
