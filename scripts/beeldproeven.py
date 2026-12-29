"""Kies de beeldproeven voor een wijziging of draai de volledige set voor een release.

Ze tekenen met de engine en hebben een videokaart met Vulkan 1.3, ray queries en mesh shaders nodig, en de Slang-SDK
van de engine. GitHub heeft die videokaart niet, dus deze proeven draaien op een eigen machine.
"""

import argparse
import os
from pathlib import Path
import subprocess


# Korte, unieke voorvoegsels van de Rust-tests. Een proef mag in meer groepen zitten.
PROEVEN = {
    "sjablonen": ["graphic::proef::elk_vast_sjabloon"],
    "tekst": ["graphic::proef::tekst_met_trema", "graphic::proef::een_portret"],
    "stijl": ["graphic::proef::een_kleurverloop", "graphic::proef::een_kleur_of_een_afbeelding",
              "graphic::proef::glasplaten"],
    "kaart": ["kaart::proef::gpu::de_kaart_komt", "kaart::proef::gpu::de_overvloeier",
              "kaart::proef::gpu::een_rit_blijft"],
    "labels": ["kaart::proef::gpu::alle_teksten"],
    # de tests van het programma `studio`
    "ar": ["tests::wat_voor_het_paneel", "tests::het_land_landt"],
    "videowand": ["kaart::proef::gpu::de_videowand"],
    "zaal": ["graphic::proef::achter_zaal_donker", "graphic::proef::microfoons_blijven", "kaart::proef::gpu::de_echte_zaal"],
    "snelheid": ["graphic::proef::graphics_met_glasplaten", "graphic::proef::een_afbeelding_overnemen",
                 "layout2d::proef::snelheid::"],
}

# Deze proeven hebben ook een ingepakte Zaal nodig (UITSLAGAVOND_ZAAL).
ZAAL = tuple(PROEVEN["zaal"])
# Niet in `volledig`: tijdmetingen zeggen alleen iets als de machine verder niets doet, en de beelden van de
# streken zonder videokaart zijn om zelf te bekijken.
APART = (*PROEVEN["snelheid"], "layout2d::proef::beelden::")

RENDERER = "crates/renderer/"


def groepen(pad):
    if pad == "crates/gedeeld/src/tablet.rs" or (pad.endswith((".md", ".py")) and pad != "scripts/beeldproeven.py"):
        return set()
    if pad in {"scripts/beeldproeven.py", "uitrol/maak-pakket.sh", "Cargo.toml", "Cargo.lock", ".cargo/config.toml",
               RENDERER + "Cargo.toml", RENDERER + "src/app.rs"}:
        return {"stijl", "sjablonen", "kaart", "zaal", "keten"}
    if pad in {"scripts/renderer-beeld.sh", "crates/server/src/main.rs", "crates/server/src/lib.rs"}:
        return {"keten"}
    if pad.startswith("zaal/"):
        return {"zaal"}
    if pad.startswith(("assets/kaart", "crates/server/src/camera.")):
        return {"kaart"}
    if not pad.startswith((RENDERER, "crates/gedeeld/")):
        return set()

    naam = Path(pad).stem
    if naam == "videowand":
        return {"videowand"}
    if naam == "ar" or "/src/ar/" in pad or naam.startswith("studio_") or (naam == "studio" and "/kaart/" not in pad):
        return {"ar"}
    if naam in {"kaart", "kaartbeeld"} or "/src/kaart/" in pad or naam.startswith("kaart_"):
        return {"kaart", "labels"}
    if naam == "samenstelling" or "/src/samenstelling/" in pad:
        return {"stijl", "tekst", "sjablonen", "kaart", "zaal", "keten"}
    if pad == RENDERER + "src/main.rs" or naam in {"kwaliteit", "opname", "uitzending"}:
        return {"zaal", "keten"}
    if naam in {"zaal", "licht", "zaalprofiel"} or "/src/zaal/" in pad:
        return {"zaal"}
    if naam in {"camera", "camerarit", "vaste_ritten", "ruimte"}:
        return {"kaart"}
    if naam == "glasplaten":
        return {"stijl"}
    if naam in {"kabinetsteller", "kamer", "coalitie", "zetelbalk", "stemming", "strook", "grafieken", "doorrekening",
                "duiding", "opbouw", "uitslagindeling", "cijfers"}:
        return {"sjablonen"}
    if naam in {"animatie", "bestanden", "letters", "vrijstaand", "persoonskaart"} or "/fonts/" in pad:
        return {"tekst", "sjablonen"}
    if naam in {"volger", "volging", "main", "scherm", "voorbeeld", "miniatuur"}:
        return {"keten"}
    # Ook nieuwe of gedeelde rendereronderdelen krijgen een visuele controle.
    return {"stijl", "tekst", "sjablonen", "kaart"}


def kies(basis):
    if not basis or not basis.strip("0"):
        # Geen commit om mee te vergelijken: alles.
        return {"volledig"}
    # Bij hernoemen tellen zowel het oude als het nieuwe pad mee.
    paden = subprocess.check_output(["git", "diff", "--no-renames", "--name-only", "-z", basis, "HEAD", "--"])
    return {groep for pad in paden.split(b"\0") if pad for groep in groepen(os.fsdecode(pad))}


def proefsets(selectie, proeven, zaal):
    if "volledig" in selectie:
        # Een apart proces per module beperkt het geheugengebruik van de Vulkan-driver.
        modules = {}
        for naam in proeven:
            if naam.startswith(APART) or not zaal and naam.startswith(ZAAL):
                continue
            modules.setdefault(naam.split("::")[0], []).append(naam)
        if not modules:
            raise SystemExit("Geen beeldproeven gevonden")
        return list(modules.values())

    # Cargo meldt ook succes bij nul treffers. Vang hernoemde proeven expliciet af.
    gekozen = set()
    for groep in set(selectie) - {"keten"}:
        if groep == "zaal" and not zaal:
            print("Zaalproeven overgeslagen: zet UITSLAGAVOND_ZAAL op een ingepakte Zaal")
            continue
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
            # Apart: samen in één opdracht zet cargo extra features aan op gedeelde crates, en dan
            # bouwt `cargo test -p renderer` hierna die crates en de engine opnieuw.
            subprocess.run(["cargo", "build", "--locked", "-p", "server"], check=True)
            subprocess.run(["cargo", "build", "--locked", "-p", "renderer"], check=True)
        subprocess.run(["scripts/renderer-beeld.sh", str(bewijs)], check=True)
    if set(selectie) == {"keten"}:
        return

    profiel = ["--release"] if release else []
    cargo = ["cargo", "test", "--locked", "-p", "renderer", "--lib", "--bins", *profiel, "--", "--ignored"]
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
