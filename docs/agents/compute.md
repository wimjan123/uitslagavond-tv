# Compute and build cache guidelines

How agents and developers should build and test `uitslagavond-tv` without avoidable rebuilds or Cargo lock contention.

There is one Cargo workspace: `crates/gedeeld`, `crates/server`, `crates/tracking` and `crates/renderer`. The Renderer
draws with [heaven-engine](https://github.com/wimjan123/heaven), a Git dependency on `master` that `Cargo.lock` pins to one
commit. Move to a newer engine with `cargo update heaven-asset heaven-bake heaven-gpu heaven-render`, and run the GPU tests afterwards.

## 1. Build `server` and `renderer` in separate Cargo invocations

Cargo unifies dependency features across every `-p` passed in one command. Combining `server` with `renderer` turns on
extra features on shared crates, and then `cargo test -p renderer` compiles those crates again. These groups keep the
features the same:

```bash
# Fast state and server checks
cargo test --locked -p gedeeld -p server

# Renderer unit tests and builds
cargo test --locked -p renderer
cargo build --locked -p server
cargo build --locked -p renderer

# Tracking tests
cargo test --locked -p tracking

# What CI checks in Renderer-beeld
cargo clippy --locked -p renderer --all-targets -- -D warnings
```

None of these need a GPU or the Slang SDK. `crates/renderer` has its own `rustfmt.toml`: format it with
`cargo fmt -p renderer`.

### Focused checks

The `gedeeld` and `server` crates each group their integration tests into one `integratie` binary. Filter by module
with `presets::` or by name with `preset` to include cases in other modules. Run these from the repository root
after `npm ci` in `dashboard` for the Node tests.

```bash
scripts/cargo-werk.sh test --locked -p gedeeld --test integratie -- preset favoriet ar_en_uitzending
scripts/cargo-werk.sh test --locked -p server --lib opslag::
(cd dashboard && node --test src/presets/*.test.ts src/regie/{favorieten,herstel,take,toetsen}.test.ts)
```

To check the Rust exports without changing the dashboard files, run [`scripts/controleer-typen.sh`](../../scripts/controleer-typen.sh). It compares a fresh export
of the types and dashboard defaults with `dashboard/src/typen`, including files that are no longer generated.

## 2. GPU tests

The engine needs a Vulkan 1.3 GPU with ray queries and mesh shaders, and compiles its shaders with the Slang SDK in
`~/.cache/heaven-engine/sdk`. Prepare the SDK once per machine, from a checkout of the engine:

```bash
python3 tools/setup.py --no-dlss
```

GitHub runners have no such GPU and lavapipe cannot stand in for one, so CI skips every test marked `#[ignore]`. After a
change to the picture, run the affected groups on a GPU machine and say in the PR which ones ran:

```bash
python3 scripts/beeldproeven.py --basis origin/main       # name the groups for the commits on this branch
python3 scripts/beeldproeven.py kaart labels              # draw those
UITSLAGAVOND_ZAAL=<zaalpakket> python3 scripts/beeldproeven.py volledig   # everything, as before a release
python3 scripts/beeldproeven.py --release snelheid        # timings, only on a machine that does nothing else
```

`volledig` covers `graphic::proef::`, `kaart::proef::gpu::`, the tests in `src/bin/studio.rs` and
`scripts/renderer-beeld.sh` (server and Renderer together). Pictures land in `target/renderer-beeld`, or in
`UITSLAGAVOND_BEWIJS`. A single test:

```bash
cargo test --locked -p renderer --lib -- --ignored --nocapture --test-threads 1 kaart::proef::gpu::de_kaart_komt
```

Every fixed Sjabloon as a PNG, without a GPU:

```bash
UITSLAGAVOND_BEWIJS=<folder> cargo test --locked -p renderer --release --lib -- --ignored layout2d::proef::beelden::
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
