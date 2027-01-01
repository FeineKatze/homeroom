//! Generates `ui/src/api/bindings.ts` from the commands, and checks that the
//! committed file is current:
//!
//! ```sh
//! cargo test -p homeroom-app --features typegen bindings
//! UPDATE_BINDINGS=1 cargo test -p homeroom-app --features typegen bindings
//! ```

use homeroom_core::{AppError, Event};
use specta_typescript::Typescript;
use tauri_specta::{Builder, collect_commands};

use super::*;
use crate::host::{CORE_EVENT, LOG_EVENT};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/api/bindings.ts");

fn generate() -> String {
    let builder = Builder::<tauri::Wry>::new()
        .commands(commands!(collect_commands))
        // Sent as an event, so no command mentions it.
        .typ::<Event>()
        // What a failed command rejects with.
        .typ::<AppError>()
        .constant("CORE_EVENT", CORE_EVENT)
        .constant("LOG_EVENT", LOG_EVENT)
        // Millisecond times are far below 2^53.
        .dangerously_cast_bigints_to_number();
    let file = std::env::temp_dir().join(format!("bindings-{}.ts", std::process::id()));
    builder
        .export(Typescript::default(), &file)
        .expect("exporting types");
    let text = std::fs::read_to_string(&file).expect("reading the export");
    let _ = std::fs::remove_file(file);
    text
}

#[cfg(test)]
#[test]
fn bindings_are_up_to_date() {
    let fresh = generate();
    if std::env::var_os("UPDATE_BINDINGS").is_some() {
        std::fs::create_dir_all(std::path::Path::new(PATH).parent().unwrap()).unwrap();
        std::fs::write(PATH, &fresh).unwrap();
        return;
    }
    let committed = std::fs::read_to_string(PATH).unwrap_or_default();
    assert!(
        fresh == committed.replace("\r\n", "\n"),
        "ui/src/api/bindings.ts is out of date. Run:\n  \
         UPDATE_BINDINGS=1 cargo test -p homeroom-app --features typegen bindings"
    );
}
