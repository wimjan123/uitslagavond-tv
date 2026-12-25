"""Kies de beeldproeven voor een wijziging of draai de volledige set voor een release."""

import argparse
import os
from pathlib import Path
import subprocess


# Korte, unieke voorvoegsels van de Rust-tests. Een proef mag in meer groepen zitten.
PROEVEN = {
    "tekst": ["proef_beeld::de_titelkaart", "proef_beeld::tekst", "proef_beeld::de_naambalk"],
    "stijl": ["proef_beeld::een_kleurverloop", "proef_beeld::de_titelkaart"],
    "kaart": ["proef_kaart::een_provinciezoom", "proef_provincie::proef_provincie_de_zetelbalk_staat"],
    "labels": ["proef_kaart::de_partijnaam_blijft"],
    "zetels": ["proef_beeld::de_zetelstrook_eerste_kamer", "proef_beeld::de_doorrekening", "proef_beeld::elke_duiding"],
    "kabinet": ["proef_beeld::de_kleine_kabinetsteller", "proef_beeld::de_kabinetsstand"],
    "coalitie": ["proef_beeld::de_meerderheidsbalk"],
    "ar": ["proef_ar::wat_voor_het_paneel", "proef_ar::de_eerste_kamer_en_het_kabinet"],
    "videowand": ["proef_videowand::proef_videowand_een_tik", "proef_videowand::proef_videowand_meerderheid"],
}

# Deze proeven hebben een apart geëxporteerd 3D-model en een echte GPU nodig.
ZAAL = (
    "proef_gpu::",
    "proef_kaart::overvloeien_van_de_echte_eerste_kamerzaal",
    "proef_provincie::proef_provincie_de_zetelbalk_van_de_eerste_kamer",
)


def groepen(pad):
    if pad.endswith(".md") or pad == "crates/gedeeld/src/tablet.rs":
        return set()
    if pad in {".github/workflows/ci.yml", "scripts/beeldproeven.py", "uitrol/maak-pakket.sh",
               "Cargo.toml", "Cargo.lock", ".cargo/config.toml"}:
        return {"stijl", "kaart", "keten"}
    if pad in {"scripts/renderer-beeld.sh", "crates/server/src/main.rs", "crates/server/src/lib.rs"}:
        return {"keten"}
    if pad.startswith(("assets/kaart", "zaal/", "crates/server/src/camera.")):
        return {"kaart"}
    if not pad.startswith(("crates/renderer/", "crates/gedeeld/")):
        return set()

    naam = Path(pad).stem
    if naam in {"videowand", "proef_videowand"}:
        return {"videowand"}
    if naam in {"ar", "proef_ar"} or "/src/ar/" in pad:
        return {"ar"}
    if naam in {"kaart", "kaartbeeld", "proef_kaart", "proef_provincie"} or "/src/kaart/" in pad:
        return {"kaart", "labels"}
    if naam in {"camera", "camerarit", "vaste_ritten", "lens", "ruimte", "zaal", "zaalprofiel"}:
        return {"kaart"}
    if naam in {"kabinetsteller", "kamer"}:
        return {"kabinet"}
    if naam == "coalitie":
        return {"coalitie"}
    if naam in {"zetelbalk", "doorrekening", "duiding", "opbouw", "kleurgolf", "uitslagindeling", "cijfers"}:
        return {"zetels"}
    if naam in {"animatie", "bestanden", "persoonskaart"} or "/fonts/" in pad:
        return {"tekst"}
    if naam in {"volger", "volging", "main", "opname", "scherm", "voorbeeld"}:
        return {"keten"}
    # Ook nieuwe of gedeelde rendereronderdelen krijgen een visuele controle.
    return {"stijl", "tekst", "kaart"}


def kies(basis):
    if not basis or not basis.strip("0"):
        # Eerste push van een integratiebranch zonder voorgaande commit.
        return set(PROEVEN) | {"keten"}
    # Bij hernoemen tellen zowel het oude als het nieuwe pad mee.
    paden = subprocess.check_output(["git", "diff", "--no-renames", "--name-only", "-z", basis, "HEAD", "--"])
    return {groep for pad in paden.split(b"\0") if pad for groep in groepen(os.fsdecode(pad))}


def proefsets(selectie, proeven, zaal):
    if "volledig" in selectie:
        # Een apart proces per module beperkt het geheugengebruik van de Vulkan-driver.
        modules = {}
        for naam in proeven:
            if not zaal and naam.startswith(ZAAL):
                continue
            modules.setdefault(naam.split("::")[0], []).append(naam)
        if not modules:
            raise SystemExit("Geen beeldproeven gevonden")
        return list(modules.values())

    # Cargo meldt ook succes bij nul treffers. Vang hernoemde proeven expliciet af.
    gekozen = set()
    for groep in set(selectie) - {"keten"}:
        for prefix in PROEVEN[groep]:
            treffers = [naam for naam in proeven if naam.startswith(prefix)]
            if not treffers:
                raise SystemExit(f"Beeldproef ontbreekt: {prefix}")
            gekozen.update(treffers)
    return [sorted(gekozen)] if gekozen else []


def draai(selectie, release):
    bewijs = Path(os.environ.get("UITSLAGAVOND_BEWIJS", "target/renderer-beeld")).resolve()
    bewijs.mkdir(parents=True, exist_ok=True)
    os.environ["UITSLAGAVOND_BEWIJS"] = str(bewijs)
    if "volledig" in selectie or "keten" in selectie:
        if not release:  # Het pakketscript heeft beide programma's al gebouwd.
            # Bouw server en renderer apart: samen in één opdracht zet cargo extra features aan op
            # gedeelde crates, waardoor `cargo test -p renderer` hierna heel Bevy opnieuw bouwt.
            subprocess.run(["cargo", "build", "--locked", "-p", "server"], check=True)
            subprocess.run(["cargo", "build", "--locked", "-p", "renderer"], check=True)
        subprocess.run(["scripts/renderer-beeld.sh", str(bewijs)], check=True)
    if set(selectie) == {"keten"}:
        return

    profiel = ["--release"] if release else []
    cargo = ["cargo", "test", "--locked", "-p", "renderer", *profiel, "--", "--ignored"]
    lijst = subprocess.check_output([*cargo, "--list"], text=True).splitlines()
    proeven = [regel.removesuffix(": test") for regel in lijst if regel.endswith(": test")]
    for tests in proefsets(selectie, proeven, os.environ.get("UITSLAGAVOND_ZAAL")):
        subprocess.run([*cargo, "--test-threads", "1", "--exact", *tests], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--basis", help="toon de groepen voor de wijzigingen sinds deze commit")
    parser.add_argument("--release", action="store_true", help="gebruik de release-build van het pakketscript")
    parser.add_argument("groepen", nargs="*")
    args = parser.parse_args()
    if args.basis is not None:
        print(" ".join(sorted(kies(args.basis))))
    elif args.groepen:
        draai(args.groepen, args.release)
    else:
        parser.error("geef een basiscommit, groepen of 'volledig' op")
