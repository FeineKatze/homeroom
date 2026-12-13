# UI design decisions

Agreed before building. The sketch is `Layout.png`.

## Layout (desktop)

- Two independent panels. Left: **Manage**, **Calendar**, **WebUntis**,
  **Settings**. Right: **Tasks/Events**, **Devices**.
- **Manage:** add forms for tasks and events. Title, optional date and `HH:MM`
  time (empty: no time), description with a gray placeholder, color picker.
- **Editing:** click an item in a list or the calendar; it fills the Manage form
  with a Save button. A repeating item asks "this date or all dates?". The repeat
  rule of an existing series cannot be changed.
- **Calendar:** month view from Monday, `<` `>` arrows, tasks and events.
- **WebUntis:** placeholder for now. The owner's screenshot of the real WebUntis
  timetable is the model for **this pane only**: week from Monday to Friday,
  arrows and "Heute", lesson periods down the side.
- **Devices:** pairing buttons, device list, name, discovery mode.
- **Settings:** debug log.
- Warnings (networking off, weak key storage) are a strip across the top.
- Panels keep roughly the sketch's proportions and stay side by side down to a
  minimum window size.
- The phone layout is designed later.

## Colors and themes

- Color picker: pick a preset or a custom color. Preset names are optional.
  WebUntis subjects are added as presets once that integration exists.
- **Light and dark from the start**, and more themes must be easy to add: no
  component names a color, all come from theme variables.
- Adding a theme: a file in `ui/src/styles/themes/`, its import in
  `ui/src/main.ts`, and a line in `ui/src/theme.ts`. A test fails if a color is
  written anywhere else.
- The legacy UI is the starting point for the look. `legacy-ui/` is frozen; copy
  from it, do not change it.
