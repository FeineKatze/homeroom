//! Try the folder sync with a real sync tool: see README.md. Test data only:
//! the state file is not encrypted.

use std::{fs, path::Path};

use anyhow::{Context, Result, bail};
use cloud_lab::{Folder, KEY_LEN, new_name, random};
use schoolsync_core::{NewTask, doc::TaskDoc};

const USAGE: &str = "usage:
  cloud-lab key <keyfile>
  cloud-lab <folder> <keyfile> <statefile> sync | list | add <title>";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["key", file] => {
            if Path::new(file).exists() {
                bail!("{file} exists already");
            }
            fs::write(file, random::<KEY_LEN>()?)?;
        }
        [folder, key, state, ref command @ ..] => {
            let key: [u8; KEY_LEN] = fs::read(key)
                .context("cannot read the key")?
                .try_into()
                .ok()
                .context("not a key file")?;
            let id = format!("{state}.id");
            if !Path::new(&id).exists() {
                fs::write(&id, new_name()?)?;
            }
            let folder = Folder::new(Path::new(folder), &fs::read_to_string(&id)?, &key)?;
            let mut doc = match fs::read(state) {
                Ok(bytes) => TaskDoc::load(&bytes)?,
                Err(_) => TaskDoc::new(),
            };
            match command {
                ["add", title] => {
                    doc.add(NewTask {
                        title,
                        ..Default::default()
                    })?;
                }
                ["sync"] | ["list"] => {}
                _ => bail!("{USAGE}"),
            }
            let report = folder.sync(&mut doc)?;
            fs::write(state, doc.save())?;
            println!(
                "merged {}, {}",
                report.merged,
                if report.wrote { "wrote" } else { "unchanged" }
            );
            for (file, why) in report.skipped {
                println!("skipped {file}: {why}");
            }
            if command == ["list"] {
                for task in doc.tasks() {
                    println!("- {}", task.title);
                }
            }
        }
        _ => bail!("{USAGE}"),
    }
    Ok(())
}
