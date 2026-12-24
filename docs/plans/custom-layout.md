# Customizable tabs and layouts

Part of the [roadmap](../roadmap.md), under "Optional". Research only, written
2026-12-15. Since then (2026-12-24) the tabs can be arranged ([../ui-design.md](../ui-design.md),
"Arranging the tabs"); what follows about free-form layouts is still open.

## As it was when this was written

- **PC:** two panels. Left: Manage, Calendar, WebUntis, Notes, Settings (gear).
  Right: Tasks/Events, Devices ([../ui-design.md](../ui-design.md)). `App.svelte`
  builds the two lists in code and `Tabs.svelte` shows one pane at a time; the left
  one's choice is `view.left`.
- **Phone:** four bottom tabs (Tasks, Calendar, WebUntis, Notes); Devices and
  Settings at the top right; the order and the places are fixed in `Phone.svelte`.
- Display preferences already live in `localStorage` per device (week start, tap
  adds, time selector, language, theme).

## A ladder of ideas, from small to big

1. **Phone tab position**: bottom (default) or top. Tiny: a setting and one CSS
   switch. The FAB and the keyboard handling ([ui-design.md](../ui-design.md),
   "Phone polish") must follow.
2. **Hide or reorder tabs**: hide WebUntis if unused (very likely wanted once
   WebUntis is optional, see the [roadmap](../roadmap.md)), reorder the bottom tabs.
   The panes stay mounted, so hidden ones need care. Settings must stay reachable.
3. **Which pane lives in which panel on the PC** (for example Notes on the right,
   Tasks on the left), by a setting with two lists, no dragging.
4. **Drag and drop** to move a tab to the other panel or to reorder (list sort
   libraries exist; for docking, the Svelte 5 [Horizon Layout](https://sveltethemes.dev/horizon-engine/horizon-layout)
   takes a tab onto another panel and stores the layout in localStorage; for plain
   reordering [@thisux/sveltednd](https://github.com/thisuxhq/sveltednd) or
   [@horuse/svelte-dnd](https://sveltethemes.dev/Horuse/svelte-dnd)).
   These were found by search only; none has been tried, and the usual docking
   libraries (dockview, golden-layout, gridstack) were not looked at.
5. **Free layouts** (any number of panels, splits, floating windows): a window manager
   inside the app. Large, hard to test, hard on touch, and it makes "same sections on
   phone and PC" meaningless. Probably not worth it.

## Things that get harder with every step

- **Tests, docs and the design rule** "Settings are the same on both" assume fixed
  tabs; every tab combination multiplies what must work (the phone Add screen, the
  back button order, the keyboard hiding).
- **Phone vs PC**: the phone and the PC layouts are chosen by window size, so a
  saved layout needs one setting per layout or a stored list per layout.
- **Sync**: layout is a per-device display choice (not synced), like the other
  display settings; whether a user wants it on all devices is a separate question.
- **Accessibility**: tabs that move need labels, keyboard order and announcements.
- **Resizable panes** ([resizable-panes.md](resizable-panes.md)) is the first piece
  and fits the same stored-layout place.

## Decided (2026-12-16)

- **Reach: plain settings only** (rungs 1–3: phone tab position, hide and reorder
  tabs, which pane is in which PC panel). No drag and drop.
- **Only Settings can never be hidden.** Hidden tabs must stay reachable somewhere,
  so they can be seen and opened without adding and removing them (for example a
  "More"/overflow place that lists the hidden tabs). Where exactly is still to design.

The list below is what was open before.

## Decisions needed

1. Which rung of the ladder is the goal? I'd suggest 1–3 (plain settings, no drag
   and drop), and see if more is missed.
2. Stored where: one "layout" object in localStorage per device.
3. What can never be hidden (Settings, Devices?).

## Steps (for rungs 1–3, once decided)

1. A small `layout settings` module (stored object with a default, validation of
   what is stored: unknown or missing tabs are healed to the default).
2. `App.svelte` and `Phone.svelte` build their tab lists from it.
3. Settings: a "Layout" section (PC and phone, only what applies, per the Settings
   rule): tab position on the phone, which tabs, which panel on the PC, reset to the
   default.
4. Tests for healing a bad stored value and for each choice; docs.
