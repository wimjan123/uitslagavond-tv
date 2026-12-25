//! Bakt de versie in: de versie uit Cargo.toml plus de laatste commit die de Rust-code of
//! ingebakken bestanden raakte, zoals `0.1.0+4a46080`. Zo weigert de server een Renderer uit
//! andere Rust-code, zonder dat een docs- of dashboard-commit alle crates opnieuw bouwt.
//! Zonder git (een bronpakket) blijft het alleen de versie uit Cargo.toml.

use std::path::Path;
use std::process::Command;

/// Paden die het gedrag van de server of de Renderer bepalen (code, manifesten, ingebakken assets).
const RUST_PADEN: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "crates",
    "assets",
    "zaal/tweede-kamer.json",
    "zaal/eerste-kamer-proef.json",
    "zaal/tests",
];

fn git(args: &[&str]) -> Option<String> {
    let uit = Command::new("git").args(args).output().ok()?;
    uit.status.success().then(|| String::from_utf8_lossy(&uit.stdout).trim().to_string())
}

fn versie_commit() -> Option<String> {
    let mut args = vec!["log", "-1", "--format=%h", "--abbrev=7", "HEAD", "--"];
    args.extend_from_slice(RUST_PADEN);
    if let Some(commit) = git(&args)
        && !commit.is_empty()
    {
        return Some(commit);
    }
    // In een ondiepe clone (--depth=1) zonder Rust-wijziging in HEAD terugvallen op HEAD zelf.
    git(&["rev-parse", "--short=7", "HEAD"]).filter(|c| !c.is_empty())
}

fn main() {
    let pakket = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let versie = match versie_commit() {
        Some(commit) => format!("{pakket}+{commit}"),
        None => pakket,
    };
    println!("cargo:rustc-env=UITSLAGAVOND_VERSIE={versie}");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    // Opnieuw bij een nieuwe commit: HEAD en de branch-ref waar HEAD naar wijst.
    // Volg packed-refs alleen als de losse branch-ref ontbreekt; anders laat elke `git fetch`
    // of `git gc` in een andere worktree dit build-script opnieuw draaien.
    if let (Some(map), Some(gemeen)) =
        (git(&["rev-parse", "--git-dir"]), git(&["rev-parse", "--git-common-dir"]))
    {
        let mut paden = vec![Path::new(&map).join("HEAD")];
        if let Some(r) = git(&["symbolic-ref", "-q", "HEAD"]) {
            let losse_ref = Path::new(&gemeen).join(r);
            if losse_ref.exists() {
                paden.push(losse_ref);
            } else {
                paden.push(Path::new(&gemeen).join("packed-refs"));
            }
        }
        for p in paden.into_iter().filter(|p| p.exists()) {
            println!("cargo:rerun-if-changed={}", p.display());
        }
    }
}
