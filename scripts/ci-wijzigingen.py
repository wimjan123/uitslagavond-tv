"""Bepaal welke CI-onderdelen geraakt worden door wijzigingen sinds een basiscommit."""

import argparse
import os
import subprocess


ALTIJD_ALLES = {
    ".github/workflows/ci.yml",
    "scripts/ci-wijzigingen.py",
    "scripts/test-ci-wijzigingen.py",
}

KAART_BESTANDEN = {
    "scripts/cbs-naar-kaart.py",
    "scripts/kaart-naar-vorm.py",
    "scripts/kiesraad-naar-invoer.py",
    "scripts/kiesraad-partijen.json",
    "scripts/stemwaarden-ps-2027.json",
    "scripts/test-kaartbestand.py",
    "scripts/test-kiesraad-naar-invoer.py",
}


def jobs_voor_pad(pad):
    if pad in ALTIJD_ALLES:
        return {"rust", "dashboard", "kaartbestand"}
    if pad.endswith(".md"):
        return set()

    jobs = set()
    if (
        pad in {"Cargo.toml", "Cargo.lock", "scripts/controleer-typen.sh"}
        or pad.startswith((".cargo/", "crates/", "assets/", "cijfers/", "stoelenplan/", "dashboard/src/typen/", "zaal/tests/"))
        or (pad.startswith("zaal/") and pad.endswith(".json"))
    ):
        jobs.add("rust")
    if pad.startswith("dashboard/"):
        jobs.add("dashboard")
    if pad in KAART_BESTANDEN or pad.startswith(("assets/", "scripts/fixtures/")):
        jobs.add("kaartbestand")
    return jobs


def geraakt(basis):
    if not basis or not basis.strip("0"):
        return {"rust", "dashboard", "kaartbestand"}
    paden = subprocess.check_output(
        ["git", "diff", "--no-renames", "--name-only", "-z", basis, "HEAD", "--"]
    )
    return {job for pad in paden.split(b"\0") if pad for job in jobs_voor_pad(os.fsdecode(pad))}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--basis", required=True, help="basiscommit voor git diff")
    parser.add_argument("job", choices=("rust", "dashboard", "kaartbestand"))
    args = parser.parse_args()
    print("true" if args.job in geraakt(args.basis) else "false")
