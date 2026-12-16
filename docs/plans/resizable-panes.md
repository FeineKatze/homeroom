# Resizable left and right panes (PC)

Part of the [roadmap](../roadmap.md), under "Need to look at". Research only.
Written 2026-12-15.

## Now

`ui/src/App.svelte`: the PC frame is a CSS grid, `grid-template-columns: minmax(0,
8fr) minmax(0, 5fr)` ("roughly the proportions of the sketch" in `Layout.png`),
with a 2px border between the two sections. The phone layout has no panes, so
this is PC only. The window cannot get narrower than 760px (set by the UI).

## Options

1. **Build it ourselves** (recommended): a small separator element between the
   panes. About 60 lines and no dependency. Pointer events with pointer capture
   (the `drag` actions in `ui/src/swipe.ts` already do the capture and the
   click suppression), keyboard arrows, double-click to reset, a stored ratio.
2. **A library**: [PaneForge](https://www.npmjs.com/package/paneforge) (Svelte
   components `PaneGroup`, `Pane`, `PaneResizer`; shadcn-svelte's Resizable is built
   on it), [@geoffcox/svelte-splitter](https://www.npmjs.com/package/@geoffcox/svelte-splitter)
   (CSS grid, arrow keys, double-click reset, nesting) and
   [svelte-splitpanes](https://github.com/The-SpanishInquisition/svelte-splitpanes).
   Faster to start; a new dependency (ask first), and more than two panes are not
   needed here.

## Decided (2026-12-16)

- **Build the splitter ourselves**, no library.
- **No collapsing for now**: resizing with minimum widths and a double-click reset.

## Behavior to decide

- **Minimum width of each pane**, so that nothing breaks. The calendar month and the
  add form need some width: measure, then set something like 320px for each (also
  limited by the 760px minimum window, 760 = 2 × 320 + room for the handle).
- **Stored per device** (localStorage, like the other display settings), as a ratio,
  not pixels, so a different window size still looks right.
- **Reset:** double-click on the handle, and maybe an entry in Settings (section
  "General", same on both layouts is not needed, since the phone has no panes; this
  is a PC-only setting like the phone-only calendar one).
- **Collapse a pane** (drag to the edge or a button) so one pane has the full window.
  Optional; probably later.
- **Accessibility**: the handle is `role="separator"`, focusable, `aria-orientation`
  vertical, a label ("Resize panels"; into `i18n/en-US.ts`), arrow keys move by a
  step, Home/End go to the limits. The
  [APG window splitter](https://masup9.github.io/apg-patterns-examples/patterns/windowsplitter/svelte/)
  pattern also uses `aria-valuenow`/`aria-controls`; one source (Telerik) says
  `aria-valuenow` adds nothing for a two-pane layout. Check the W3C APG page itself
  before deciding.
- **Touch screens on a wide window** (a tablet or a Windows touch laptop): the handle
  should be wide enough to hit (a 12px hit area around the 2px line).

## Steps

1. Decide the points above; measure the smallest useful width of each pane.
2. A `Splitter.svelte` and the grid driven by a CSS variable for the ratio.
3. Store and restore the ratio; reset on double-click.
4. Tests: keyboard moves it and keeps the limits, the stored value is used, the phone
   layout has no handle.
5. Update [../ui-design.md](../ui-design.md) ("Layout (desktop)").
