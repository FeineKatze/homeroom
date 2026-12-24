# cloud-lab

A prototype of syncing through a folder that something else carries (Syncthing, a
Nextcloud or Dropbox client). It is apart from the app and uses its document only. Plan
and findings: [../docs/plans/cloud-sync.md](../docs/plans/cloud-sync.md).

Each device writes one encrypted file of its own, with a random name, and merges all
others (`src/lib.rs`). What a sync tool can do to those files is in `tests/folder.rs`:

```
cargo test                                      # in cloud-lab/
cargo test --release sizes -- --nocapture       # file sizes
```

## Trying it with a real sync tool

With two computers that share a folder. **Test data only**: the state file and the key
file are not protected.

```
cargo run -- key lab.key                                  # once; copy lab.key to the other
cargo run -- <shared folder> lab.key a.state add "milk"   # computer 1
cargo run -- <shared folder> lab.key b.state list         # computer 2, once the file arrived
```

`sync` does the same without listing. Each run says what it merged, whether it wrote its
file, and which files it had to skip.
