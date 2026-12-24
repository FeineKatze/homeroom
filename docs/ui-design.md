# UI design decisions

What is planned next, and WebUntis: [roadmap.md](roadmap.md).

Agreed before building. The sketch is `Layout.png`: **check it before laying out
anything**, and follow its arrangement. One exception: on **Devices** this device's
name stays at the top, above pairing.

## Layout (desktop)

- Two independent panels. Left: **Manage**, **Calendar**, **WebUntis**,
  **Notes**, and
  **Settings** as a gear icon. Right: **Tasks/Events**, **Devices**. This is the
  default: see "Arranging the tabs".
- **Manage:** add forms for tasks and events. Title, optional date and `HH:MM`
  time (empty: no time), description with a gray placeholder, color picker.
- **Editing:** click an item in a list or the calendar; it fills the Manage form
  with a Save button. A repeating item asks "this date or all dates?". The repeat
  rule can be changed, and then applies from the edited date on.
  Color presets are renamed, recolored and removed at the bottom of Manage.
- **Calendar:** month view, `<` `>` and Today, and a menu to jump to a month and
  year. Weeks start on Monday, Sunday or Saturday (Settings). Sundays are
  colored, days of the neighboring months are grayed. A whole day is a filled
  chip, a time in one day an outlined one with a thick left edge, several days
  one strip. Weeks grow with what is in them.
- **WebUntis:** placeholder for now. The owner's screenshot of the real WebUntis
  timetable is the model for **this pane only**: week from Monday to Friday,
  arrows and "Heute", lesson periods down the side.
- **Notes:** several synced notes, each with an optional name
  (else its first line) and an optional color from the presets. A list with
  "+ New" beside a plain-text editor that saves by itself. Deleted notes can be
  restored from "Recently deleted". Markdown, if ever, needs asking first.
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

## Language

- No text is written into a component: all of it is in `ui/src/i18n/`, one file
  per language. A new language is a file of the same shape and a line in
  `LANGUAGES`.
- Settings: follow the system, or choose one. So far there is only English (US).
- Settings also has the date format: the system's regional one, or a fixed one.
  Times of day follow the system's.
- Error messages from the backend are English for now.

## Reminders

- Tasks and events with a date have one: the standard (15 minutes before, or
  08:00 on the day without a time), none, 1 day before, or custom: up to 60 days
  before, at a time of day or some hours or minutes before.
- A setting of each device, **off** until turned on.
- They show as a bar in the app and as system notifications (see below). Later: the
  desktop tray, so the PC reminds with the window closed.

- "Keep running when closed" (PC only, off by default): closing hides the window and a
  tray icon (Open Homeroom, Quit) stays.
- "Sync in the background" (Android only, off by default): a service keeps the app
  syncing with its window closed, with a permanent notification (Stop button). When on,
  Settings shows the battery advice and "Open app settings".
- "Start at login" (PC only, off by default): the system starts it with `--hidden`;
  it stays hidden if "Keep running" is on and shows its window otherwise.

## Forms

- Why adding or saving failed is said in that form, in red; for tasks and events
  between the date and the description. Other failures show across the top.
- A time field adds the `:` itself once the hour is certain.
- A click on a time field opens a selector: by default a clock face (24 hours in
  two rings, then minutes). Settings, Advanced can switch to columns (arrows,
  scroll wheel, dragging; 1 hour and 5 minute steps). No lesson time shortcuts
  for now.
- **Recently deleted** (bottom of Manage): deleting a task or event, or one date
  of a series, can be undone, so it takes one click. What cannot be undone always
  takes two: "Delete for good", removing a color preset, Unpair and Revoke.
- Deleted tasks, events and notes are removed for good after 30 days. Settings:
  never, 7, 30 or 90 days, the same on all devices.

## Phone layout

Shown when the window is at most 700px wide (or a phone on its side), by size and
not by system, so a narrow browser window shows it too. Mockup: the "Homeroom
phone layout" artifact. Everything one tap away, no side or burger menu:

- Bottom tabs: Tasks, Calendar, WebUntis, Notes. Top right: Devices and Settings.
  This is the default: see "Arranging the tabs".
- A + button on Tasks opens the add forms on a screen of its own; so does tapping
  an item. A back arrow in the top bar, and Android's back button, leave it, and
  Devices and Settings, for the tab they were opened from.
- Tasks is one list: open tasks, events, then done tasks, with "Recently deleted"
  at the bottom. Rows are at least 56px high, every control at least 44px, and
  each row keeps its visible trash button (no swiping).
- Add and edit share one screen (the Manage pane, shown full screen): a Tasks/Events
  switch showing one form, one column, controls of at
  least 44px. The date, time and color choices rise from the bottom of the screen,
  and the date and time fields open them instead of the keyboard.
- Calendar on a phone, as in Samsung's calendar: the month fills the screen and
  days show their entries as text chips (title on up to two lines). The selected
  day's list is pulled up from below with a finger: the month shrinks along with
  the finger, its entries turn into bars (filled for a whole day or several,
  outlined for a time), and on letting go the list is out or away, depending on
  how far it got or how fast it was flicked. Pushing down on the month or the
  list's top edge, or Android's back, puts it away again. The list has a button
  to add on the day.
- Dragging sideways on the month moves the months along with the finger (the one
  before and after are drawn too) and lets go to the one with more of the screen;
  on the list it changes the day. The selected day has a thin gray line; each
  month remembers its own (today, or the 1st, until one is tapped), so that moving
  between months does not move it. The month's name is the button for the choice
  of month. A tap on a day with entries selects it and opens its list; on an empty
  day it opens Add, unless turned off in Settings (phone only).
- Notes on a phone: a list with a search field (names and first lines), a +
  button, and "Recently deleted" at the bottom. A note opens on a screen of its
  own, with a back arrow (and Android's back button) to the list. It saves by
  itself, also on leaving. A new note left with nothing written in it (and no
  name) is not kept, not even in Recently deleted.
- "Recently deleted" for notes works like the one for tasks and events, on the PC
  too: a list at the bottom with Restore and a two click "Delete for good".
- Settings: the same sections and titles on phone and PC, one list under small
  headings (General, Calendar, Reminders, Deleted items, Colors on the phone,
  Advanced), Advanced always open. **Keep it so: a change to Settings goes into
  both**, except for a setting that only makes sense on one platform (the
  "tap on an empty calendar day" setting is phone only; the color presets are in
  Settings on the phone and in Manage on the PC). On a phone each setting is a
  row, with its menu at the right; "Recently deleted" stays where things are
  deleted from: the Tasks list and the Notes list.
- Devices on a phone: the same layout as on the PC, with controls and text of
  the size used everywhere else, and the two ways to pair side by side.
- Scanning a pairing code (phone only): Devices has a "Scan QR code" button above
  Show code / Enter code. It opens the camera full screen (`components/Scanner.svelte`,
  `platform/scan.ts`, ported from the old UI with the `jsqr` package); a code that
  starts with `SS1` pairs at once, any other QR code gets a message and scanning
  goes on, a refused or missing camera says so and leaves entering the code. Cancel
  and Android back close it; the camera is also closed when the app goes to the
  background.
- Phone polish: every control is at least 44px high by one rule in `styles/controls.css`
  (a component that sizes its own controls, like the calendar's day cells, wins).
  While a text field is focused (`layout.typing`) the bottom tabs and the + button
  step aside, and the frame follows the height that is really visible
  (`--app-height`, from `visualViewport`), so the keyboard does not cover what is
  typed. Android back closes, newest first: an open sheet (date, time, color), the
  month picker, the pulled-up calendar day list, an open note, the scanner, the
  covering screens (Add, Devices, Settings).
- Debug log: under Advanced in Settings, on phone and PC alike (`components/DebugLog.svelte`),
  a fold-out "Debug log" with the backend's last 300 lines, time and message, errors in
  the danger color (and marked for screen readers). It follows the end only if the reader
  is already at the end. Listens first, then loads `log_lines`, then adds what arrived in
  between that the load does not have (matched on time and message).
- WebUntis (optional, off until set up): a "WebUntis" section in Settings, on phone and
  PC alike (`components/UntisSetup.svelte`): server, school, user name, password, and
  Connect, which logs in and only then keeps the settings; connected, it shows who and
  where, with Disconnect (two clicks). The school is suggested from the server's first
  part. The password field is emptied after every try and never shown again. Nothing is
  filled in by default. The WebUntis tab is only there once it is set up.
- WebUntis week (`panes/WebUntis.svelte`, layout in `untisWeek.ts`), after `Layout.png`
  and the look of WebUntis itself: user name, week with `<` `>` and Today; Monday to
  Friday with the school's periods down the side and a small gap at longer breaks. A
  lesson is a neutral card with the subject's color as a bar at the left: teacher,
  subject, room. Changed lessons have a green tint and outline, cancelled ones red and
  struck through (theme colors, not the school's status colors). In a shared slot
  cancelled lessons make way for those that take place; they, and lessons beyond one
  (phone) or two (PC) side by side, are behind a narrow strip with their number. Tap
  or click opens all details (sheet on the phone). On a phone the weeks are dragged sideways with the finger, as the
  calendar's months are; on a PC only the arrows change the week, and dragging the mouse
  selects a card's text. A week the school does not show, or that could not be fetched,
  says so with "Try again" over the empty day columns, so nothing above the grid moves;
  when there are saved lessons, it is a strip below them. On a
  weekend the coming week is shown first. The saved week appears at once; a week
  older than five minutes is asked for again, then the weeks next to it. A replaced
  teacher or room is marked green, a dropped one struck through (such a lesson counts
  as changed; its details give the full name if a loaded week has it, as WebUntis sends
  only the short one). "Mine" and the class's name switch between one's own lessons and all of
  the class's; it starts on one's own.
  Tapping or clicking a day's head shows that day alone, again the week. There, as many
  lessons stand side by side as stay readable in the width (at least 64px each on a
  phone, 88px on a PC; cancelled ones too, if all fit), and the arrows and dragging go by school day.
- Sending the WebUntis login: in Settings, when connected, one "Send to <device>"
  button for every paired device that is online (`UntisSend.svelte`). The other device
  shows a bar at the top of the app with Accept and Decline (`UntisOffer.svelte`).
- "Startup tab" (Settings, General; kept per device, `startTab.svelte.ts`): the tab the
  app opens on, among those of the main panel (PC) or the bottom bar (phone), except
  Settings. Without a choice, the first of them.
- Settings rows look the same on PC and phone: name left, control right, all controls
  the same width; on a PC a row is at most 32rem wide.
- "Add my subjects from WebUntis", with the color presets (Manage on a PC, Settings on a
  phone), shown when WebUntis is set up: adds a preset per own subject, by its full
  name and in the school's color, skipping names that exist.
- A form for something with a time has "Also notify when it starts": a second reminder
  at the start time, stored as `+start` after the reminder setting (`"30+start"`). Not
  shown for a whole day or when editing one date of a series.
- Settings, "Notify when new items start" (shared by all devices) ticks that box for new
  items until it is clicked in the form.
- Reminders also go out as system notifications (`platform/notify.ts`, the Tauri
  notification plugin). Switching them on asks for permission; Settings says when it
  was refused, and has "Send test notification".
- On Android the core plans the reminders (the next 60 days, the 100 soonest) and hands
  them to the phone's exact alarms, so they ring with the app closed
  (`core/src/reminders.rs`, `ReminderAlarms.kt`). It plans again after every change of
  the data, also a synced one, and the app only shows the bar then. The text of the
  notification is the date and time. Done, deleted and switched off are cancelled.

## Recently deleted

Opened, each of the two lists (tasks/events, notes) has **Delete all** above its entries;
like "Delete" for one entry it asks with a second click ("Sure?").

## Erasing all data

The last section of Settings, "Danger zone" (the same on PC and phone): **Erase all data…**
says what goes and asks once more, naming that it reaches all paired devices.

## Importing a calendar

The calendar's header has **Import** (an icon on a phone), opening a dialog titled
"Import calendar": the whole screen on a phone, a window on a PC
(`components/CalendarImport.svelte`). A box for a link or the text, **Preview**, then
what would be added with the rest faded, the skipped entries with reasons, one color,
"Include past events" and "Standard reminders", and **Import N**. Tapping beside it does
not close it, so that pasted text is not lost.

In that dialog "Group under one color" is ticked by default: the entries follow a preset
named after the calendar, edited where the other colors are. Its first page lists
"Imported calendars", each with **Delete** (asks again: it is for good) and, if it came
from a link, **Refresh**, which adds what is new there. The result of an import or a
refresh offers **Undo**.

## Arranging the tabs

Settings, "Tabs" (`components/TabEditor.svelte`, kept per device in `tabs.svelte.ts`):
three lists, on a PC side by side (Hidden, Main panel, Side panel), on a phone stacked
(Hidden, Bottom bar, Top bar). A tab is dragged between them (a phone: by its handle),
or moved with the arrow keys on the handle; "Reset tabs" goes back to the default.

Settings cannot be hidden, nor Manage on a PC, nor Tasks on a phone (its + adds). The
main panel and the bottom bar need a tab; an empty side panel gives the main one the
whole width. A phone has room for five tabs at the bottom and three at the top.
WebUntis shows only with a login, wherever it is. Manage is not a tab on a phone.

## Timetable: what is over

On today's column a line marks the current time and what is above it is faded; days
before today are faded as a whole, later days not at all. Before the first period there
is no line and nothing faded, after the last the whole day is. A period's row stands for
its whole time (`dayProgress` in `untisWeek.ts`). It moves every 30 seconds while open.
Today without any lesson (a holiday) has no line and nothing faded.

## Keeping the lists current

All lists come from the backend (`state.svelte.ts`); nothing is edited in place.

- An action (`act`, `attempt`) is followed by a reload of what it can have changed: its
  `scope` is `"items"` (tasks, events, due, recently deleted), `"notes"` or `"all"`.
  Events from the core and a one minute timer reload everything.
- Deleting, ticking, skipping a date, trashing a note and the buttons of "Recently
  deleted" change the lists at once (`hideItem`, `markDone`, …), before the backend has
  answered, so that quick repeated taps work on a slow phone. If it fails, the reload
  puts things back and the error shows.
- A reload is not shown if an action was started or finished since it was asked for: it
  would show the old state. The reload after that action brings the newest. Events of the
  data changes that an action itself causes are skipped meanwhile.
- A test that holds back a backend answer must release it in the end (`held()` in
  `App.test.ts`), or no later reload is shown.
