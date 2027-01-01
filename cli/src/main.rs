//! Headless front end for `homeroom-core`.

use std::{
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use homeroom_core::{
    Change, DEFAULT_COLOR, Device, DiscoveryMode, Event, ImportOptions, Kind, NewEvent, NewTask,
    Node, NodeOptions, When, ics, secrets, time,
};
use rustyline::{DefaultEditor, ExternalPrinter};

#[derive(Parser)]
#[command(name = "homeroom-cli", about = "Homeroom without a window")]
struct Args {
    /// Where identity, peers and tasks are stored.
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    /// UDP port to listen on (saved in the data directory).
    #[arg(long, global = true)]
    port: Option<u16>,
    /// How to find peers (saved in the data directory).
    #[arg(long, global = true, value_enum)]
    discovery: Option<Discovery>,
    /// Turn mDNS off, to simulate a network that blocks it.
    #[arg(long, global = true)]
    no_mdns: bool,
    /// Also use the loopback interface, for testing without any network.
    #[arg(long, global = true)]
    loopback: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Discovery {
    /// LAN discovery only
    Lan,
    /// LAN first, then known addresses after a few seconds
    Auto,
    /// LAN and known addresses at once
    Known,
}

#[derive(Subcommand)]
enum Command {
    /// Create this device's identity.
    Init {
        /// Name shown to paired devices.
        #[arg(long)]
        name: Option<String>,
    },
    /// Show a one-time pairing code and wait for the other device.
    PairCode,
    /// Pair using the code shown on the other device.
    Pair {
        code: String,
    },
    /// List paired devices.
    Peers,
    /// List notes.
    Notes {
        /// The recently deleted ones instead.
        #[arg(long)]
        deleted: bool,
    },
    /// Print a note.
    ShowNote {
        id: String,
    },
    /// Add a note.
    AddNote {
        #[arg(long)]
        name: Option<String>,
        /// The note's text.
        #[arg(long)]
        text: Option<String>,
    },
    /// Replace the text of a note.
    WriteNote {
        id: String,
        text: String,
    },
    DeleteNote {
        id: String,
    },
    RestoreNote {
        id: String,
    },
    /// List the color presets.
    Presets,
    /// Add a color preset.
    AddPreset {
        /// #rrggbb.
        color: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Rename or recolor a preset.
    EditPreset {
        id: String,
        #[arg(long)]
        color: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },
    DeletePreset {
        id: String,
    },
    /// Add a task.
    AddTask {
        title: String,
        /// Due, as YYYY-MM-DD or YYYY-MM-DDTHH:MM.
        #[arg(long)]
        due: Option<String>,
        /// IANA time zone of --due (default: this device's).
        #[arg(long)]
        tz: Option<String>,
        /// Recurrence rule, e.g. FREQ=WEEKLY.
        #[arg(long)]
        repeat: Option<String>,
        /// #rrggbb. Empty goes back to the default gray.
        #[arg(long)]
        color: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Id of a color preset to follow.
        #[arg(long)]
        preset: Option<String>,
    },
    /// Add a calendar event.
    AddEvent {
        title: String,
        /// YYYY-MM-DDTHH:MM, or YYYY-MM-DD for all day.
        #[arg(long)]
        start: String,
        #[arg(long)]
        end: Option<String>,
        /// IANA time zone (default: this device's).
        #[arg(long)]
        tz: Option<String>,
        /// Recurrence rule, e.g. FREQ=WEEKLY;BYDAY=MO.
        #[arg(long)]
        repeat: Option<String>,
        /// #rrggbb. Empty goes back to the default gray.
        #[arg(long)]
        color: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Id of a color preset to follow.
        #[arg(long)]
        preset: Option<String>,
    },
    /// Add the events and to-dos of a calendar file (.ics).
    Import {
        file: PathBuf,
        /// Only show what would be added.
        #[arg(long)]
        dry_run: bool,
        /// #rrggbb for everything added.
        #[arg(long)]
        color: Option<String>,
        /// Id of a color preset to follow.
        #[arg(long)]
        preset: Option<String>,
        /// Also what is over already.
        #[arg(long)]
        include_past: bool,
        /// Remind of entries without an alarm at the standard time.
        #[arg(long)]
        standard_reminders: bool,
        /// Put them under one color preset, named after the calendar.
        #[arg(long)]
        group: bool,
    },
    /// List tasks and events.
    List,
    /// Mark a task done (an unambiguous ID prefix is enough).
    Done {
        id: String,
        /// Mark it not done instead.
        #[arg(long)]
        undo: bool,
        /// Which date of a repeating task, YYYY-MM-DD.
        #[arg(long)]
        date: Option<String>,
    },
    /// Change a task or event. For a series this changes every date.
    Edit {
        id: String,
        #[arg(long)]
        title: Option<String>,
        /// Due or start: YYYY-MM-DD or YYYY-MM-DDTHH:MM. Empty removes a
        /// task's date.
        #[arg(long)]
        start: Option<String>,
        /// End of an event. Empty removes it.
        #[arg(long)]
        end: Option<String>,
        /// IANA time zone. On its own, keeps the clock times in the new zone.
        #[arg(long)]
        tz: Option<String>,
        /// #rrggbb. Empty goes back to the default gray.
        #[arg(long)]
        color: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Id of a color preset to follow.
        #[arg(long)]
        preset: Option<String>,
    },
    /// Change one date of a repeating task or event.
    Except {
        id: String,
        /// The date the rule gives it, YYYY-MM-DD.
        date: String,
        /// Leave this date out.
        #[arg(long, conflicts_with_all = ["restore", "reset", "start", "end", "title", "tz"])]
        cancel: bool,
        /// Bring a cancelled date back.
        #[arg(long, conflicts_with_all = ["reset", "start", "end", "title", "tz"])]
        restore: bool,
        /// Drop every change to this date.
        #[arg(long, conflicts_with_all = ["start", "end", "title", "tz"])]
        reset: bool,
        /// Move to YYYY-MM-DD or YYYY-MM-DDTHH:MM.
        #[arg(long)]
        start: Option<String>,
        #[arg(long)]
        end: Option<String>,
        /// Empty follows the series again.
        #[arg(long)]
        title: Option<String>,
        /// IANA time zone of --start and --end.
        #[arg(long)]
        tz: Option<String>,
        /// #rrggbb for this date only.
        #[arg(long)]
        color: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Id of a color preset to follow.
        #[arg(long)]
        preset: Option<String>,
    },
    /// Delete a task or event, with all its dates.
    Delete {
        id: String,
    },
    /// Add an address to try for a peer, as host or host:port.
    AddAddress {
        peer: String,
        address: String,
    },
    /// Unpair a device, on this device only.
    RemovePeer {
        peer: String,
    },
    /// Permanently shut a device out, on every paired device.
    Revoke {
        peer: String,
    },
    /// List revoked devices.
    Revoked,
    /// Check that `tailscale status` alone is enough to reach a peer. Stored
    /// addresses are ignored, not deleted. The peer must be running.
    ProbeTailscale {
        peer: String,
    },
    /// Sync until interrupted, logging what happens.
    Run,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let default_log = match args.command {
        Command::Run => "warn,homeroom_core=info",
        _ => "error",
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| default_log.into()),
        )
        .with_target(false)
        .with_writer(|| Log)
        .with_ansi(std::io::stderr().is_terminal())
        .init();

    let data_dir = match &args.data_dir {
        Some(d) => d.clone(),
        None => directories::ProjectDirs::from("io.github", "feinekatze", "homeroom")
            .context("no home directory; pass --data-dir")?
            .data_dir()
            .to_path_buf(),
    };
    let device = Arc::new(Device::open_with(
        &data_dir,
        &host_name(),
        secrets::os_store(),
    )?);
    if args.port.is_some() || args.discovery.is_some() {
        device.update_settings(|s| {
            if let Some(port) = args.port {
                s.port = port;
            }
            if let Some(d) = args.discovery {
                s.discovery = match d {
                    Discovery::Lan => DiscoveryMode::Lan,
                    Discovery::Auto => DiscoveryMode::Auto,
                    Discovery::Known => DiscoveryMode::Known,
                };
            }
        })?;
    }
    let options = NodeOptions {
        mdns: !args.no_mdns,
        include_loopback: args.loopback,
        ..NodeOptions::default()
    };

    if device.settings_were_reset() {
        eprintln!(
            "warning: the settings file was damaged; standard settings are used (the old one \
             is settings.json.damaged)"
        );
    }
    if let Some(warning) = device.data_key_warning() {
        eprintln!("warning: {warning}");
    }
    match args.command {
        Command::Run => run(device, &data_dir, options).await,
        command => execute(command, &device, &data_dir, &options, None).await,
    }
}

/// Do one command. `node` is the running one, inside the shell of `run`.
async fn execute(
    command: Command,
    device: &Arc<Device>,
    data_dir: &Path,
    options: &NodeOptions,
    node: Option<&Node>,
) -> Result<()> {
    match command {
        Command::Init { name } => {
            if let Some(name) = name {
                device.set_name(&name)?;
            }
            let settings = device.settings();
            println!("Device ID:   {}", device.id());
            println!("Name:        {}", settings.name);
            println!("Port:        {}", settings.port);
            println!("Data dir:    {}", data_dir.display());
            println!("Private key: {}", device.key_location());
            println!("Data key:    {}", device.data_key_location());
        }
        Command::PairCode => match node {
            // The running node announces in the log who paired.
            Some(node) => print_code(&node.pairing_code()?)?,
            None => pair_code(device.clone(), options.clone()).await?,
        },
        Command::Pair { code } => match node {
            Some(node) => {
                let peer = node.pair(&code).await?;
                println!("Paired with {} ({})", peer.name, peer.id);
            }
            None => {
                let node = client(device, options).await?;
                let peer = node.pair(&code).await?;
                println!("Paired with {} ({})", peer.name, peer.id);
                node.shutdown().await;
            }
        },
        Command::Peers => {
            let peers = device.peers();
            if peers.is_empty() {
                println!("No paired devices.");
            }
            for p in peers {
                println!("{}  {}", p.id, p.name);
                match (p.last_sync, p.last_path, &p.last_addr) {
                    (Some(t), Some(path), Some(addr)) => {
                        println!("    last sync {} via {path} ({addr})", ago(t))
                    }
                    _ => println!("    never synced"),
                }
                for a in &p.addresses {
                    let kind = if a.tailnet { "tailnet" } else { "local" };
                    println!("    {kind:7} {}", a.addr);
                }
                for a in &p.manual_addresses {
                    println!("    manual  {a}");
                }
            }
        }
        Command::Notes { deleted } => {
            for n in device.notes(deleted) {
                let title = n.name.unwrap_or(n.preview);
                println!("{}  {title}", n.id);
            }
        }
        Command::ShowNote { id } => println!("{}", device.note(&id)?.text),
        Command::AddNote { name, text } => {
            let id = device.add_note(name.as_deref(), None, None)?;
            if let Some(text) = text {
                device.save_note(&id, &text, &device.note(&id)?.version)?;
            }
            println!("Added {id}");
        }
        Command::WriteNote { id, text } => {
            device.save_note(&id, &text, &device.note(&id)?.version)?;
        }
        Command::DeleteNote { id } => device.delete_note(&id)?,
        Command::RestoreNote { id } => device.restore_note(&id)?,
        Command::Import {
            file,
            dry_run,
            color,
            preset,
            include_past,
            standard_reminders,
            group,
        } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("cannot read {}", file.display()))?;
            let found = ics::read_here(&text)?;
            for skipped in &found.skipped {
                println!("skipped  {}  ({:?})", skipped.title, skipped.reason);
            }
            if dry_run {
                let known = device.known_entries(&found.name, &found.entries);
                for entry in &found.entries {
                    let mark = if known.contains(&entry.uid) {
                        "here"
                    } else if entry.past && !include_past {
                        "past"
                    } else {
                        "new"
                    };
                    let when = entry.start.as_ref().map(When::display).unwrap_or_default();
                    println!("{mark:<8} {when:<12} {}", entry.title);
                }
            } else {
                let options = ImportOptions {
                    color,
                    preset,
                    include_past,
                    standard_reminders,
                    group,
                    link: None,
                };
                let done = device.import(&found.name, &found.entries, &options)?;
                println!(
                    "Added {}, already here {}, over {}.",
                    done.added, done.known, done.past
                );
            }
        }
        Command::Presets => {
            for p in device.presets() {
                println!("{}  {}  {}", p.id, p.color, p.name.unwrap_or_default());
            }
        }
        Command::AddPreset { color, name } => {
            let preset = device.add_preset(name.as_deref(), &color)?;
            println!("Added {}", preset.id);
        }
        Command::EditPreset { id, color, name } => {
            device.update_preset(&id, name.as_deref(), color.as_deref())?;
        }
        Command::DeletePreset { id } => device.delete_preset(&id)?,
        Command::AddTask {
            title,
            due,
            tz,
            repeat,
            color,
            description,
            preset,
        } => {
            let due = due.map(|d| When::parse(&d, tz.as_deref())).transpose()?;
            let task = device.add_task(NewTask {
                color: color.as_deref(),
                preset: preset.as_deref(),
                description: description.as_deref(),
                title: &title,
                due,
                rrule: repeat.as_deref(),
            })?;
            println!("Added {}", task.id);
        }
        Command::AddEvent {
            title,
            start,
            end,
            tz,
            repeat,
            color,
            description,
            preset,
        } => {
            let parse = |s: &str| When::parse(s, tz.as_deref());
            let event = device.add_event(NewEvent {
                color: color.as_deref(),
                preset: preset.as_deref(),
                description: description.as_deref(),
                title: &title,
                start: parse(&start)?,
                end: end.as_deref().map(parse).transpose()?,
                rrule: repeat.as_deref(),
            })?;
            println!("Added {}", event.id);
        }
        Command::List => {
            let agenda = device.agenda(&time::today())?;
            let mut series = std::collections::BTreeSet::new();
            for (tasks, items) in [(true, agenda.tasks), (false, agenda.events)] {
                for i in items {
                    let mark = match (tasks, i.done) {
                        (false, _) => "  @",
                        (true, true) => "[x]",
                        (true, false) => "[ ]",
                    };
                    let date = i.date.as_ref().map(|d| format!(" {d}")).unwrap_or_default();
                    let when = i
                        .when
                        .map(|w| format!("  {}", w.display()))
                        .unwrap_or_default();
                    let end = i
                        .end
                        .map(|w| format!(" to {}", w.display()))
                        .unwrap_or_default();
                    let rule = i
                        .rrule
                        .as_ref()
                        .map(|r| format!("  [{r}]"))
                        .unwrap_or_default();
                    let changed = if i.changed { "  (changed)" } else { "" };
                    let color = match i.color.as_str() {
                        DEFAULT_COLOR => String::new(),
                        color => format!("  {color}"),
                    };
                    println!(
                        "{mark} {}{date}  {}{when}{end}{rule}{color}{changed}",
                        i.id, i.title
                    );
                    for line in i.description.iter().flat_map(|d| d.lines()) {
                        println!("      {line}");
                    }
                    if i.rrule.is_some() && i.date.is_some() {
                        series.insert(i.id);
                    }
                }
            }
            for id in series {
                for i in device.cancelled_occurrences(&id)? {
                    let date = i.date.unwrap_or_default();
                    println!("  - {id} {date}  {}  (cancelled)", i.title);
                }
            }
        }
        Command::Edit {
            id,
            title,
            start,
            end,
            tz,
            color,
            description,
            preset,
        } => {
            let id = resolve(&id, record_ids(device))?;
            let change = Change {
                color: color.as_deref(),
                preset: preset.as_deref(),
                description: description.as_deref(),
                title: title.as_deref(),
                start: start.as_deref(),
                end: end.as_deref(),
                tz: tz.as_deref(),
            };
            match device.item(&id)?.kind {
                Kind::Task => device.update_task(&id, &change)?,
                Kind::Event => device.update_event(&id, &change)?,
            }
        }
        Command::Except {
            id,
            date,
            cancel,
            restore,
            reset,
            start,
            end,
            title,
            tz,
            color,
            description,
            preset,
        } => {
            let id = resolve(&id, record_ids(device))?;
            let change = Change {
                color: color.as_deref(),
                preset: preset.as_deref(),
                description: description.as_deref(),
                title: title.as_deref(),
                start: start.as_deref(),
                end: end.as_deref(),
                tz: tz.as_deref(),
            };
            let changes = change.title.is_some()
                || change.start.is_some()
                || change.end.is_some()
                || change.tz.is_some()
                || change.color.is_some()
                || change.preset.is_some()
                || change.description.is_some();
            if cancel {
                device.cancel_occurrence(&id, &date)?;
            } else if restore {
                device.restore_occurrence(&id, &date)?;
            } else if reset {
                device.reset_occurrence(&id, &date)?;
            } else if changes {
                device.edit_occurrence(&id, &date, &change)?;
            } else {
                bail!("say what to change, or --cancel, --restore or --reset");
            }
        }
        Command::Done { id, undo, date } => {
            let id = resolve(&id, device.tasks().into_iter().map(|t| t.id))?;
            match date {
                Some(date) => device.set_occurrence_done(&id, &date, !undo)?,
                None => device.set_task_done(&id, !undo)?,
            }
        }
        Command::Delete { id } => {
            let tasks = device.tasks().into_iter().map(|t| t.id);
            let events: Vec<String> = device.events().into_iter().map(|e| e.id).collect();
            let id = resolve(&id, tasks.chain(events.iter().cloned()))?;
            if events.contains(&id) {
                device.delete_event(&id)?;
            } else {
                device.delete_task(&id)?;
            }
        }
        Command::AddAddress { peer, address } => {
            let peer = resolve(&peer, device.peers().into_iter().map(|p| p.id))?;
            device.add_manual_address(&peer, &address)?;
        }
        Command::RemovePeer { peer } => {
            let peer = resolve(&peer, device.peers().into_iter().map(|p| p.id))?;
            device.remove_peer(&peer)?;
        }
        Command::Revoke { peer } => {
            let peer = resolve(&peer, device.peers().into_iter().map(|p| p.id))?;
            device.revoke_peer(&peer)?;
            println!("Revoked. The others learn of it when they next sync with this device.");
        }
        Command::Revoked => {
            let devices = device.revoked_devices();
            if devices.is_empty() {
                println!("No revoked devices.");
            }
            for d in devices {
                let name = d.name.as_deref().unwrap_or("(name unknown)");
                let you = if d.this_device { "  (this device)" } else { "" };
                let when = d.revoked_at.map(ago).unwrap_or_else(|| "?".into());
                let by = d.revoked_by.unwrap_or_else(|| "?".into());
                println!("{}  {name}{you}\n    revoked {when} by {by}", d.id);
            }
        }
        Command::ProbeTailscale { peer } => {
            let peer = resolve(&peer, device.peers().into_iter().map(|p| p.id))?;
            let found = match node {
                Some(node) => node.probe_tailscale(&peer).await,
                None => {
                    let node = client(device, options).await?;
                    let found = node.probe_tailscale(&peer).await;
                    node.shutdown().await;
                    found
                }
            };
            println!("Reached through tailscale status alone at {}", found?);
        }
        Command::Run => bail!("already running"),
    }
    Ok(())
}

async fn run(device: Arc<Device>, data_dir: &Path, options: NodeOptions) -> Result<()> {
    eprintln!("device {} ({})", device.settings().name, device.id());
    eprintln!("private key: {}", device.key_location());
    eprintln!("data key: {}", device.data_key_location());
    let node = Node::start(device.clone(), options.clone()).await?;
    // Not for a service, nor in the background, where reading the terminal
    // would stop the program.
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() && in_foreground() {
        let settings = terminal_settings();
        let ended = tokio::select! {
            r = shell(&device, data_dir, &options, &node) => r,
            r = interrupted() => r,
        };
        if let Ok(mut printer) = ABOVE_PROMPT.lock() {
            *printer = None;
        }
        if let Some(settings) = settings {
            let _ = std::process::Command::new("stty").arg(settings).status();
        }
        ended?;
    } else {
        interrupted().await?;
    }
    node.shutdown().await;
    Ok(())
}

/// A line typed into the shell.
#[derive(Parser)]
#[command(name = "homeroom", no_binary_name = true)]
struct Line {
    #[command(subcommand)]
    command: Command,
}

/// Where log lines go while the shell has a prompt up.
static ABOVE_PROMPT: Mutex<Option<Box<dyn ExternalPrinter + Send>>> = Mutex::new(None);

/// The log's output: above the prompt, if there is one.
struct Log;

impl Write for Log {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut printer) = ABOVE_PROMPT.lock()
            && let Some(printer) = printer.as_mut()
            && printer
                .print(String::from_utf8_lossy(line).into_owned())
                .is_ok()
        {
            return Ok(line.len());
        }
        std::io::stderr().write(line)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stderr().flush()
    }
}

/// Take commands until `exit`, Ctrl-C or Ctrl-D.
async fn shell(
    device: &Arc<Device>,
    data_dir: &Path,
    options: &NodeOptions,
    node: &Node,
) -> Result<()> {
    let mut editor = DefaultEditor::new()?;
    if let Ok(mut printer) = ABOVE_PROMPT.lock() {
        *printer = Some(Box::new(editor.create_external_printer()?));
    }
    let (ask, asked) = std::sync::mpsc::channel::<()>();
    let (typed, mut lines) = tokio::sync::mpsc::unbounded_channel();
    // A thread of its own: a blocked read must not keep the program from ending.
    // It reads only when asked, so that the prompt follows the last command's output.
    std::thread::spawn(move || {
        while asked.recv().is_ok() {
            // An error is Ctrl-C, Ctrl-D or a terminal that is gone: all end it.
            let Ok(line) = editor.readline("homeroom> ") else {
                break;
            };
            // Kept for the arrow keys until the program ends, not on disk.
            let _ = editor.add_history_entry(&line);
            if typed.send(line).is_err() {
                break;
            }
        }
    });
    eprintln!("Type a command, `help` for the list or `exit` to stop.");
    loop {
        ask.send(()).ok();
        let Some(line) = lines.recv().await else {
            return Ok(());
        };
        let words = match split(&line) {
            Ok(words) => words,
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        match words.first().map(String::as_str) {
            None => {}
            Some("exit" | "quit") => return Ok(()),
            Some(_) => match Line::try_parse_from(words) {
                Ok(line) => {
                    let done = execute(line.command, device, data_dir, options, Some(node));
                    if let Err(e) = done.await {
                        eprintln!("error: {e:#}");
                    }
                }
                Err(e) => e.print()?,
            },
        }
    }
}

/// The terminal's settings, to put back if the program is ended while the shell
/// has them changed. Without `stty` (Windows) there is nothing to do.
fn terminal_settings() -> Option<String> {
    let out = std::process::Command::new("stty")
        .arg("-g")
        .stdin(std::process::Stdio::inherit())
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Words, where quotes at the start of a word (or after `=`) keep spaces.
fn split(line: &str) -> Result<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in line.chars() {
        let opens = matches!(c, '"' | '\'') && word.as_deref().is_none_or(|w| w.ends_with('='));
        match quote {
            Some(q) if c == q => quote = None,
            None if opens => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        bail!("a quote is not closed");
    }
    words.extend(word);
    Ok(words)
}

/// Whether this process owns the terminal. Only Linux says so in a file;
/// elsewhere it is taken to.
fn in_foreground() -> bool {
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return true;
    };
    // After the program's name: state, parent, group, session, terminal, owner.
    let after = stat.rsplit(')').next().unwrap_or_default();
    let fields: Vec<&str> = after.split_whitespace().collect();
    fields.get(2) == fields.get(5)
}

/// The pairing code, with a QR code of it for the phone on a terminal.
fn print_code(code: &str) -> Result<()> {
    if std::io::stdout().is_terminal() {
        let qr = qrcode::QrCode::new(code)
            .map_err(|e| anyhow::anyhow!("cannot draw the QR code: {e}"))?
            .render::<qrcode::render::unicode::Dense1x2>()
            .build();
        // Black on white whatever the terminal's colors are.
        for line in qr.lines() {
            println!("\x1b[30;107m{line}\x1b[0m");
        }
    }
    println!("{code}");
    eprintln!(
        "Scan it, or on the other device: homeroom-cli pair <code>   (valid for 5 minutes, once)"
    );
    Ok(())
}

/// A node that only dials out, for a single command.
async fn client(device: &Arc<Device>, options: &NodeOptions) -> Result<Node> {
    let options = NodeOptions {
        client_only: true,
        ..options.clone()
    };
    Node::start(device.clone(), options).await
}

async fn pair_code(device: Arc<Device>, options: NodeOptions) -> Result<()> {
    let mut events = device.subscribe();
    let (node, serving) = match Node::start(device.clone(), options.clone()).await {
        Ok(node) => (node, true),
        // Most likely `run` owns the port. It reads the pairing window from the
        // data directory, so we only need to create the code.
        Err(e) => {
            let busy = e.chain().any(|c| {
                c.downcast_ref::<std::io::Error>()
                    .is_some_and(|io| io.kind() == std::io::ErrorKind::AddrInUse)
            });
            if !busy {
                return Err(e);
            }
            (client(&device, &options).await?, false)
        }
    };
    let known: Vec<String> = device.peers().into_iter().map(|p| p.id).collect();
    print_code(&node.pairing_code()?)?;

    let wait = async {
        if serving {
            loop {
                match events.recv().await {
                    Ok(Event::Paired { name, peer_id }) => {
                        eprintln!("Paired with {name} ({peer_id})");
                        return Ok(());
                    }
                    Ok(Event::Error { message, .. }) => eprintln!("{message}"),
                    Ok(_) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(e) => return Err(anyhow::Error::from(e)),
                }
            }
        } else {
            wait_for_other_process(&device, &known).await
        }
    };
    tokio::select! {
        r = wait => r?,
        r = interrupted() => {
            device.cancel_pairing()?;
            r?;
        }
        _ = tokio::time::sleep(Duration::from_secs(300)) => bail!("pairing code expired"),
    }
    node.shutdown().await;
    Ok(())
}

/// Wait until `run`, in another process, has used up the code.
async fn wait_for_other_process(device: &Device, known: &[String]) -> Result<()> {
    let started = Instant::now();
    while device.pairing_window_open() {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    if started.elapsed() >= Duration::from_secs(299) {
        bail!("pairing code expired");
    }
    // The code is used up a moment before the device is stored.
    for _ in 0..20 {
        if let Some(p) = device.peers().into_iter().find(|p| !known.contains(&p.id)) {
            eprintln!("Paired with {} ({})", p.name, p.id);
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Paired again with a known device, or given up after wrong guesses.
    eprintln!("The code is used up. The other device says whether it paired.");
    Ok(())
}

/// Ctrl-C, or SIGTERM on Unix.
async fn interrupted() -> Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate())?;
        tokio::select! {
            r = tokio::signal::ctrl_c() => r?,
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await?;
    Ok(())
}

fn record_ids(device: &Device) -> impl Iterator<Item = String> {
    let tasks = device.tasks().into_iter().map(|t| t.id);
    tasks.chain(device.events().into_iter().map(|e| e.id))
}

/// Find the one ID starting with `prefix`.
fn resolve(prefix: &str, ids: impl Iterator<Item = String>) -> Result<String> {
    let matches: Vec<String> = ids.filter(|id| id.starts_with(prefix)).collect();
    match matches.as_slice() {
        [one] => Ok(one.clone()),
        [] => bail!("nothing with ID {prefix}"),
        _ => bail!("ID prefix {prefix} is ambiguous"),
    }
}

fn host_name() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "cli device".into())
}

fn ago(unix_ms: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    match now.saturating_sub(unix_ms) / 1000 {
        s @ 0..60 => format!("{s}s ago"),
        s @ 60..3600 => format!("{}m ago", s / 60),
        s @ 3600..86400 => format!("{}h ago", s / 3600),
        s => format!("{}d ago", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_keep_words_together() {
        let words = split(r#"add-task "read the book" --name='a b' don't "" "#).unwrap();
        let expected = ["add-task", "read the book", "--name=a b", "don't", ""];
        assert_eq!(words, expected);
        assert!(split("add-task \"open").is_err());
    }
}
