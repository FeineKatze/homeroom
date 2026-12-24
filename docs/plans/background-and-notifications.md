# Background runners + notifications

Part of the [roadmap](../roadmap.md). **Built** (2026-12-21); this is the record of the
research and steps, written from 2026-12-15 on, so notes such as "not yet tried" are of
their day. How it behaves: [../ui-design.md](../ui-design.md) ("Reminders"). What is
still to be tried: [../testing-homeroom.md](../testing-homeroom.md). Adding any plugin
needs asking first.

## Two different needs

1. **A reminder rings at the right time, also with the app closed.** This does not
   need the app to run: the system can be told "show this at 15:45".
2. **The app keeps syncing when closed** (so the phone has the PC's changes before
   the user opens it, and reminders for changed items are right). This needs a
   process that stays alive, or one the system wakes now and then.

They can be done separately, and 1 first.

## Research (starting points, not verified on devices)

- **Notifications**: the official Tauri notification plugin
  (`tauri-plugin-notification`) shows notifications on all three platforms and,
  on mobile, can schedule one for a later time, which the system delivers even if
  the app is not running. A community plugin,
  [tauri-plugin-notifications](https://github.com/Choochmeque/tauri-plugin-notifications),
  adds Android channels. Check what the official one supports in the version we
  would use (scheduling, channels, permission prompt on Android 13+).
- **Background sync**: the community plugin
  [tauri-plugin-background-service](https://docs.rs/tauri-plugin-background-service)
  runs a long-lived task: on Android as a **foreground service** (needs the
  `FOREGROUND_SERVICE` + data-sync permissions, shows a permanent notification,
  and Android 13+ asks for notification permission). On iOS it is system-scheduled
  background refresh, which behaves very differently (relevant to the "macOS and
  iOS" idea). It says to register the notification plugin first. Young and
  community made: read its code before trusting it.
- **Android limits to plan for** (from general Android knowledge, check the
  current docs): a foreground service needs a visible notification and a declared
  type; the data-sync type has time limits on recent Android versions; battery
  optimization and manufacturer "app killers" (Samsung included) can stop it;
  exact alarms need a special permission; a periodic job (WorkManager) runs at
  most every ~15 minutes and not on a schedule you control.
- **Desktop**: Tauri has a tray icon built in (a feature of Tauri itself); closing
  the window can hide it to the tray so the app, and its sync, keep running.
  Starting at login needs the autostart plugin. On Linux, tray support depends on
  the desktop environment (an extra library on some); Windows is easy.

## Decided (2026-12-16)

- **Order:** reminders first (notifications with the app open, then scheduled
  reminders on Android that ring with the app closed). Background sync after.
- **Android background sync:** a permanent notification is acceptable **as an opt-in
  setting** (off by default, with battery-optimization advice in Settings).
- **Desktop tray:** "keep running in the tray when the window closes" and "start at
  login" are two separate Settings switches, both **off** by default.
- **Plugin:** the official Tauri notification plugin. Check its scheduling support
  first; **confirm again before installing** (new dependency). Own Android code only
  where it falls short; the community background-service plugin is not the plan.

The list below is what was open before; the answers above settle 1–4.

## Notes from building step 2

(Step 3: the plugin (2.8.1) never fills `sourceJson`, the field it saves so that
scheduled ones survive a restart of the phone, and its single "send with a schedule"
saves nothing. The app uses the `batch` command and fills the field itself; check this
again on a plugin update.)

The app also sets a timer for the next reminder (`nextReminderAt`), as the 20 second
check alone made them up to 20 seconds late.

The official plugin was added (owner confirmed). It schedules on mobile only, so a PC
can notify only while the app runs. The existing "Reminders" switch covers the system
notifications too. What was sent is remembered on the device, so a restart does not
send it again. Scheduled reminders (step 3) must not send these a second time.

## Decisions needed

1. **Reminders first, sync later?** Scheduling reminders ahead (for the next days)
   on Android covers most of the value without a service. The catch: after a
   change synced from another device the schedule must be rebuilt, which only
   happens when the app runs. A foreground service for sync is the big step.
2. **Is a permanent Android notification acceptable** (the cost of a foreground
   service), and as an opt-in setting?
3. **Desktop**: tray + "keep running when the window closes" as a setting (default
   off?), and autostart as another.
4. **Which plugin(s)**: official notification plugin, plus decide on the
   background-service plugin against a small own Android service.

## Steps

1. Decide 1–4. Ask before adding any dependency.
2. **(done 2026-12-20; owner: test and due notifications work on PC and phone, Linux,
   Windows and Android builds run)** Notifications on desktop and Android with the app running (`notify.ts`): permission
   prompt, a test button in Settings, the existing reminder logic
   (`ui/src/reminders.ts`) calling it instead of only showing in-app.
3. **(built 2026-12-20)** Scheduled reminders on Android
   (`ui/src/alarms.ts`), so they ring with the app closed.
   - Owner's A54: rings with the app closed, done ones stay quiet. It was 77 s late
     without an exact-alarm permission. The owner chose automatic exact alarms
     (manifest: `USE_EXACT_ALARM`, and `SCHEDULE_EXACT_ALARM` up to Android 12);
     with them it rang
     on time. A restart of the phone is still to be tested, in a session of its own.
   - Known limit: a change from another device reaches the schedule only once the app
     has run and synced (step 5 fixes that).
4. Desktop tray: icon, menu (open, quit), close-to-tray setting, autostart setting.
   - **(built 2026-12-20, not yet tried)** "Keep running when closed" (PC, off by
     default): `app/src-tauri/src/tray.rs`. The icon exists only while it is on.
     Starting the app again shows the running window (single-instance plugin), except
     with `SCHOOLAPP_DATA_DIR` set.
     Owner: tray, menu, second start and on-time reminders with the window hidden work.
     Linux uses Tauri's `linux-ksni` backend (left click opens; no appindicator).
   - **(built 2026-12-20; owner: `--hidden` starts work with and without "Keep running")**
     "Start at login" (autostart plugin). The
     owner still has to check it, on Linux with their window manager: tiling ones
     often ignore `~/.config/autostart`, and then need a line of their own.
5. Android background sync: foreground service as a setting, with the notification
   and battery-optimization advice shown in Settings.
   - **Plan (2026-12-20); (a) is built and on trial** (`SyncService.kt`, `trial.rs`,
     both temporary; started whenever the app comes to the front):
     Found: Tauri ends the process when the window is destroyed (swipe away). The app
     now prevents that and opens a new window (`stay_without_window`); on trial again.
     Result (2026-12-20, owner's A54, USB unplugged, screen off): the process and the core
     survive a swipe away; the window comes back on opening. A change on the PC reached
     the phone's data within 2 s while swiped away, also after 16 minutes with the
     screen off. "last sync" does not move for such incremental changes, so it is no
     measure of freshness. Not yet tested: a longer idle (deep sleep, overnight), the
     process being killed (then the service restarts without the core), battery use.
     Consequences: no headless start is needed while the process lives; reminders must
     be planned in Rust, because the web view is gone (step c).
   - **(built 2026-12-20; owner: switch, notification, swipe away, Stop and app settings
     work)** The real service replaces the trial:
     `SyncService.kt`, `SyncPlugin.kt` (Tauri plugin of the app, registered in
     `background.rs`), setting kept on the phone (SharedPreferences), the process stays
     alive after a swipe only while it is on. A restarted service without the core stops
     itself after about a minute (until the headless start exists).
   - **Plan for (c), 2026-12-20, not approved yet:**
     1. **(built 2026-12-20)** Core (`core/src/reminders.rs`): the rules of `ui/src/reminders.ts` in Rust (when
        is a reminder due, key, window), plus a reconcile step that says what to set
        and cancel for an `AlarmSink`; tested here with a fake sink, including the
        cases of `reminders.test.ts` and `alarms.test.ts`.
     2. **(built 2026-12-20, not compiled or tried; nothing calls it until step 3)** Kotlin: own alarms (`AlarmManager`, exact) with a receiver that shows the
        notification, a restore after a restart of the phone, and the list kept in
        SharedPreferences. Replaces the plugin's scheduling and its `sourceJson` workaround.
     3. **(built 2026-12-20; first try: with the app swiped away the plugin call failed with "Null pointer in call_method obj", so the core now queues and Kotlin asks for it every 2 s, `takeOps`)** Glue: Rust plans at start, after every change of the data (own or synced,
        collected for a second) and at midnight; the "Reminders" setting is also kept in
        the core's settings, so no UI is needed.
     4. **(built with 3)** UI: on Android the app no longer sends system notifications itself (`alarms.ts`
        goes); the bar inside the app stays. PC unchanged.
     5. Tests on the phone: close the app, change on the PC, it rings. Restart in the
        restart session.
     Decisions: native text is the date and time only (no "daily"/"changed"); the notification
     channel stays "default" importance.
   - **Later:** (d) the core without a window after Android ended the process; an
     overnight test.
     (a) a trial: does the Rust side survive a
     foreground service with the app swiped away; (b) start the core without the web
     view (keystore included), run by a `connectedDevice` service (Android 15 limits
     `dataSync` to 6 h a day), with multicast lock and a permanent notification;
     (c) plan reminders in Rust and set the alarms natively, so synced changes reach
     them; (d) Android setting, off by default, battery advice, start after a restart.
6. Tests that can run here (scheduling logic with a mocked notifier); everything
   else needs the real devices ([../testing-homeroom.md](../testing-homeroom.md)).

## Restart test session (to do, on a day of its own)

- Phone restart: a scheduled reminder still rings afterwards.
- PC: log out and in with "Start at login" and "Keep running" on.
- Phone restart with "Sync in the background" on: the service comes back by itself.
- Overnight: does the service stay, and what does it cost in battery?
- A swiped-away sync notification does not come back with the 15 minute check.

## Plan for (d): the core without a window (approved 2026-12-21)

When Android ends the process and "Sync in the background" is on, the service starts
the core again itself.

1. **(built 2026-12-21)** Rust: the core is started by `app/src-tauri/src/host.rs`, once
   per process and without a window; the window attaches to it.
2. **(built 2026-12-21, not compiled or tried)** Kotlin and JNI: the service starts the core when it finds none, with the app's data
   folder, and stops itself only if that fails. It needs `ndk-context` (approved): the
   keystore wants the Android context that Tauri sets up with the window, so the service
   sets it up and releases it again. Left set, opening the app would crash.
3. Phone test: kill the process, the notification returns, a change arrives and rings,
   the app opens normally afterwards.
4. **(built 2026-12-21, restart after a reboot not tried)** Start the service after a phone restart too.

The first test (2026-12-21) showed that Samsung does not start the service again after
a kill: `dumpsys` had the service wanted, with no process and no restart planned. So
while the setting is on, an exact alarm (`SyncWake.kt`) starts it if needed, every 15
minutes. The owner confirmed that it brings the service back after a kill (with a
1 minute interval).
