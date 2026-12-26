# Compute and build cache guidelines

How agents and developers should build and test `uitslagavond-tv` without triggering avoidable
full Bevy rebuilds or Cargo lock contention.

## 1. Never mix `server` and `renderer` in one Cargo invocation

Cargo unifies dependency features across every `-p` passed in one command. Combining `server`
with `renderer` (or running `cargo test --workspace` and then `cargo test -p renderer`) turns
on extra features on 13 shared crates (`tracing`, `serde_core`, `futures-util`, `rand`,
`zerocopy`, `base64`, `cc`, `digest`, `nix`, `sha1`, and others) and forces Cargo to recompile
all ~600 Bevy crates a second time (~6 minutes on 8 cores).

Use these feature-consistent command groups instead:

```bash
# Fast state and server checks (~15 s incremental)
cargo test --locked -p gedeeld -p server

# Renderer unit tests and builds (matches CI Rust-tests step 2 and Renderer-beeld)
cargo test --locked -p renderer
cargo build --locked -p renderer

# Building both binaries cleanly (two commands, zero double-Bevy compile)
cargo build --locked -p server
cargo build --locked -p renderer

# Tracking tests
cargo test --locked -p tracking
```

`crates/renderer-heaven` is a workspace of its own while its engine is not public, so the root workspace and CI build
without it. Its tests need no GPU and run in under a second:

```bash
cd crates/renderer-heaven
../../scripts/cargo-werk.sh test --locked
# the time per frame, without other work on the machine
../../scripts/cargo-werk.sh test --locked --release -- --ignored --nocapture snelheid
# every fixed Sjabloon as a PNG, to look at
UITSLAGAVOND_BEWIJS=<folder> ../../scripts/cargo-werk.sh test --locked --release -- --ignored beelden::
```

Avoid running `cargo test --workspace` and then `cargo test -p renderer` against the same
`CARGO_TARGET_DIR`.

## 2. Targeted visual tests

For software-Vulkan (lavapipe) visual tests, use `scripts/beeldproeven.py` to select only the
affected visual groups instead of running the full `volledig` suite:

```bash
python3 scripts/beeldproeven.py --basis origin/main
```

## 3. Parallel local worktrees

When running local Cargo builds across multiple worktrees (outside `boat-build.sh`), use
`scripts/cargo-werk.sh` instead of ad-hoc `CARGO_TARGET_DIR` paths or `debug=0` overrides:

```bash
scripts/cargo-werk.sh test --locked -p gedeeld -p server
scripts/cargo-werk.sh --ruim-op 7
```

It isolates `CARGO_TARGET_DIR` per worktree (preventing Cargo file-lock stalls), enables `mold`
or `lld` automatically when installed, and sets `SCCACHE_BASEDIRS` plus `--remap-path-prefix`
when `sccache` is active so worktrees share compiled dependency caches.
