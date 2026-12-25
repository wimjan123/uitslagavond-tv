#!/usr/bin/env bash
# Lokale Cargo-hulp voor worktrees zonder gedeelde target-lock:
# - eigen CARGO_TARGET_DIR per worktree (voorkomt "Blocking waiting for file lock")
# - gebruikt mold of lld als die op PATH staan
# - stelt SCCACHE_BASEDIRS en --remap-path-prefix in zodra sccache actief is,
#   zodat worktrees elkaars compiler-cache delen
# - `--ruim-op [dagen]` verwijdert verlopen of verweesde worktree-caches (standaard 7 dagen)
#
# Gebruik:
#   scripts/cargo-werk.sh test --locked -p gedeeld -p server
#   scripts/cargo-werk.sh --ruim-op 7
set -euo pipefail

cache_basis=${UITSLAGAVOND_CARGO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/uitslagavond-cargo}

if [[ "${1:-}" == "--ruim-op" ]]; then
  dagen=${2:-7}
  if [[ ! -d "$cache_basis" ]]; then
    echo "Geen cache gevonden in $cache_basis"
    exit 0
  fi
  verwijderd=0
  for map in "$cache_basis"/*; do
    [[ -d "$map" ]] || continue
    verweesd=false
    if [[ -f "$map/.werkboom" ]]; then
      bron=$(<"$map/.werkboom")
      [[ -d "$bron" ]] || verweesd=true
    fi
    verlopen=false
    if [[ -n "$(find "$map" -maxdepth 0 -mtime "+$dagen" -print 2>/dev/null)" ]]; then
      verlopen=true
    fi
    if [[ "$verweesd" == true || "$verlopen" == true ]]; then
      grootte=$(du -sh "$map" 2>/dev/null | cut -f1)
      rm -rf "$map"
      echo "Verwijderd: $map ($grootte)"
      verwijderd=$((verwijderd + 1))
    fi
  done
  echo "Klaar: $verwijderd cachemap(pen) opgeruimd in $cache_basis"
  exit 0
fi

if [[ $# -eq 0 ]]; then
  echo "Gebruik: $0 <cargo-subcommando...> | --ruim-op [dagen]" >&2
  exit 2
fi

wortel=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
sleutel=$(printf '%s' "$wortel" | sha256sum | cut -c1-12)

if [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
  export CARGO_TARGET_DIR="$cache_basis/$sleutel"
  mkdir -p "$CARGO_TARGET_DIR"
  printf '%s\n' "$wortel" > "$CARGO_TARGET_DIR/.werkboom"
  touch "$CARGO_TARGET_DIR"
fi

rustflags=${RUSTFLAGS:-}

if [[ "$rustflags" != *"-fuse-ld="* ]]; then
  if command -v mold >/dev/null 2>&1; then
    rustflags="${rustflags:+$rustflags }-C link-arg=-fuse-ld=mold"
  elif command -v lld >/dev/null 2>&1; then
    rustflags="${rustflags:+$rustflags }-C link-arg=-fuse-ld=lld"
  fi
fi

sccache_actief=false
if [[ "${RUSTC_WRAPPER:-}" == *sccache* ]] || [[ "${CARGO_BUILD_RUSTC_WRAPPER:-}" == *sccache* ]]; then
  sccache_actief=true
elif grep -qs "sccache" "${CARGO_HOME:-$HOME/.cargo}/config.toml" 2>/dev/null; then
  sccache_actief=true
fi

if [[ "$sccache_actief" == true ]]; then
  if [[ -z "${SCCACHE_BASEDIRS:-}" ]]; then
    export SCCACHE_BASEDIRS="$wortel"
  elif [[ ":$SCCACHE_BASEDIRS:" != *":$wortel:"* ]]; then
    export SCCACHE_BASEDIRS="$wortel:$SCCACHE_BASEDIRS"
  fi
  if [[ "$rustflags" != *"--remap-path-prefix=$wortel="* ]]; then
    rustflags="${rustflags:+$rustflags }--remap-path-prefix=$wortel=/uitslagavond-tv"
  fi
fi

if [[ -n "$rustflags" ]]; then
  export RUSTFLAGS="$rustflags"
fi

exec cargo "$@"
