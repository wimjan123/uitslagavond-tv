#!/usr/bin/env python3
"""Pak een Zaal uit `export.py` in voor de Renderer. Vereist numpy, Pillow en het programma renderer-heaven."""

import argparse
import hashlib
import io
import json
import struct
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont


def schrijf(pad, soort, kop, **velden):
    """Het openbare HEAV-formaat. De engine doet de compressie en maakt de mipmaps."""
    data = bytearray()
    tabel = {}
    for naam, veld in velden.items():
        data.extend(bytes(-len(data) % 64))
        breed = veld.shape[1] if veld.ndim == 2 else 1
        soortveld = {
            np.dtype("uint8"): "u8",
            np.dtype("<u4"): "u32",
            np.dtype("<f4"): "f32",
        }[veld.dtype]
        tabel[naam] = {
            "at": len(data),
            "count": len(veld),
            "type": soortveld + (f"x{breed}" if breed > 1 else ""),
        }
        data.extend(veld.tobytes())
    kop = json.dumps(dict(kop, kind=soort, blobs=tabel), allow_nan=False).encode()
    pad.parent.mkdir(parents=True, exist_ok=True)
    with pad.open("xb") as f:
        f.write(struct.pack("<4sIQ", b"HEAV", 1, len(kop)))
        f.write(kop)
        f.write(bytes(-f.tell() % 64))
        f.write(data)


def lineair(hexkleur):
    c = np.array(list(bytes.fromhex(hexkleur.removeprefix("#")))) / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def assen(punten):
    return np.stack((punten[:, 0], -punten[:, 2], punten[:, 1]), axis=1)


def stiksel(beeld):
    """Bewaar alleen het contrast van de draad. De renderer kleurt het leer zelf."""
    rgb = np.asarray(beeld)[..., :3].astype(float) / 255
    lin = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    licht = lin @ [0.2126, 0.7152, 0.0722]
    gewoon = max(np.median(licht), 1e-6)
    grijs = np.clip(0.8 * licht / gewoon, 0, 1)
    return Image.fromarray((255 * grijs).round().astype(np.uint8)).convert("RGBA")


def opdruk(punten, uv):
    """Pas de opdruk in het vlak van de rug. Houd een afwijkende sticker als eigen vlak."""
    # Blender gebruikt X als zitlijn. In glTF liggen hoogte en breedte in Y en Z.
    vlak = np.column_stack((punten[:, 1:], np.ones(len(punten))))
    matrix, _, rang, _ = np.linalg.lstsq(vlak, uv, rcond=None)
    if rang == 3 and np.max(np.abs(vlak @ matrix - uv)) < 0.01:
        return matrix.astype("<f4")
    return None


def splits(p, normaal, uv, driehoeken, grens, schil):
    """Snijd ook driehoeken die door het plafond of de voorwand steken."""
    binnen = (p[:, 1] < grens["plafond_y"]) & (p[:, 2] < grens["voor_z"])
    heel = binnen[driehoeken].all(1)
    buiten = (p[driehoeken, 1] >= grens["plafond_y"]).all(1) | (p[driehoeken, 2] >= grens["voor_z"]).all(1)
    delen = [driehoeken[buiten if schil else heel]]
    extra = []
    for d in driehoeken[~(heel | buiten)]:
        rest = list(np.column_stack((p[d], normaal[d], uv[d])))
        vlakken = []
        for asnr, limiet in [(1, grens["plafond_y"]), (2, grens["voor_z"])]:
            laag, hoog = [], []
            for i, b in enumerate(rest):
                a = rest[i - 1]
                if min(a[asnr], b[asnr]) < limiet < max(a[asnr], b[asnr]):
                    snede = a + (b - a) * ((limiet - a[asnr]) / (b[asnr] - a[asnr]))
                    snede[asnr] = limiet
                    laag.append(snede)
                    hoog.append(snede)
                if b[asnr] <= limiet:
                    laag.append(b)
                if b[asnr] >= limiet:
                    hoog.append(b)
            vlakken.append(hoog)
            rest = laag
        for vlak in vlakken if schil else [rest]:
            if len(vlak) < 3:
                continue
            start = len(p) + len(extra)
            extra.extend(vlak)
            delen.append(
                np.array(
                    [[start, start + i - 1, start + i] for i in range(2, len(vlak))],
                    dtype="<u4",
                )
            )
    if extra:
        nieuw = np.asarray(extra, dtype="<f4")
        p = np.vstack((p, nieuw[:, :3]))
        richting = nieuw[:, 3:6]
        richting /= np.maximum(np.linalg.norm(richting, axis=1, keepdims=True), 1e-8)
        normaal = np.vstack((normaal, richting))
        uv = np.vstack((uv, nieuw[:, 6:]))
    return p, normaal, uv, np.concatenate(delen)


class Pakket:
    def __init__(self, bron, doel, profiel):
        self.map = doel / "raw"
        self.profiel = profiel
        inhoud = (bron / "zaal.glb").read_bytes()
        (n,) = struct.unpack_from("<I", inhoud, 12)
        self.g = json.loads(inhoud[20 : 20 + n])
        self.bin = memoryview(inhoud)[28 + n :]
        self.texturen = set()

    def lees(self, i):
        a = self.g["accessors"][i]
        v = self.g["bufferViews"][a["bufferView"]]
        t = np.dtype({5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]])
        w = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
        return np.ndarray(
            (a["count"], w),
            t,
            self.bin,
            v.get("byteOffset", 0) + a.get("byteOffset", 0),
            strides=(v.get("byteStride", t.itemsize * w), t.itemsize),
        )

    def textuur(self, info, rol):
        i = self.g["textures"][info["index"]]["source"]
        naam = f"/beeld{i}_{rol}"
        if naam not in self.texturen:
            v = self.g["bufferViews"][self.g["images"][i]["bufferView"]]
            begin = v.get("byteOffset", 0)
            im = Image.open(io.BytesIO(self.bin[begin : begin + v["byteLength"]])).convert("RGBA")
            im.thumbnail((4096, 4096), Image.Resampling.LANCZOS)
            if rol in ("ruw", "metaal"):
                im = im.getchannel("G" if rol == "ruw" else "B")
            elif rol == "stiksel":
                im = stiksel(im)
            self.bewaar(naam, im, rol)
        return naam

    def bewaar(self, naam, im, rol):
        grijs = im.mode == "L"
        kop = {
            "source": naam,
            "width": im.width,
            "height": im.height,
            "slices": 1,
            "srgb": rol == "kleur",
            "format": "r8" if grijs else "rgba8",
            "wrap": [True, True],
            "compression": "TC_Normalmap" if rol == "normaal" else "TC_Default",
        }
        schrijf(
            self.map / (naam[1:] + ".heav"),
            "texture",
            kop,
            texels=np.asarray(im).reshape(-1, 1 if grijs else 4),
        )
        self.texturen.add(naam)

    def materiaal(self, m):
        naam = m["name"]
        mat = self.profiel["materialen"]
        p = m.get("pbrMetallicRoughness", {})
        kleur = np.array(p.get("baseColorFactor", [1] * 4)[:3], float)
        ext = m.get("extensions", {})
        regels = mat.get("afwerking", {})
        passend = (k for k in regels if k.endswith("*") and naam.startswith(k[:-1]))
        a = regels.get(naam, regels.get(max(passend, key=len, default=""), {}))
        ruw = p.get("roughnessFactor", 1)
        metaal = p.get("metallicFactor", 1)
        glans = 0.5
        tint = mat.get("tinten", {}).get(naam)
        luma = np.array([0.2126, 0.7152, 0.0722])
        if naam in mat["bekleding"]:
            kleur = lineair(mat["basiskleur"])
            ruw, metaal, glans = mat["ruwheid"], 0, mat["glans"]
        elif tint:
            k = lineair(tint["kleur"])
            kleur = k * (tint["factor"] if tint.get("factor") is not None else (kleur @ luma) / max(k @ luma, 1e-6))
        grijs = kleur @ luma
        kleur = (grijs + (kleur - grijs) * a.get("verzadiging", 1)) * a.get("kleur", [1] * 3)
        if "KHR_materials_transmission" in ext:
            # De glas-shader gebruikt doorgelaten licht en de reflectie bij loodrechte inval.
            glas = {"tint": kleur.clip(0, 1).tolist()}
            if naam in mat.get("emissie", {}):
                glas["glow"] = mat["emissie"][naam]
            if a.get("ruwheid") is not None:
                glas["rough"] = [a["ruwheid"]]
            if a.get("glans") is not None:
                glas["facing"] = [a["glans"] * 0.08]
            return {"kind": "clear", "clear": True, "two_sided": True, "values": glas}
        t, w = {}, {}

        def kaart(info, veld, rol):
            t[veld] = self.textuur(info, rol)
            tr = info.get("extensions", {}).get("KHR_texture_transform", {})
            w[veld + "_uv"] = (
                np.array(tr.get("scale", [1, 1]) + tr.get("offset", [0, 0])) * a.get("fijner", 1)
            ).tolist()

        if "baseColorTexture" in p:
            rol = "stiksel" if naam == mat.get("naad") else "kleur"
            kaart(p["baseColorTexture"], "albedo", rol)
        if a.get("ruwheid") is not None:
            ruw, metaal = a["ruwheid"], a.get("metaal") or 0
        elif "metallicRoughnessTexture" in p and naam not in mat["bekleding"]:
            kaart(p["metallicRoughnessTexture"], "ruwheid", "ruw")
            if metaal:
                t["metaal"] = self.textuur(p["metallicRoughnessTexture"], "metaal")
        if "normalTexture" in m:
            kaart(m["normalTexture"], "relief", "normaal")
            w["diepte"] = [m["normalTexture"].get("scale", 1) * a.get("relief", 1)]
        licht = np.array(m.get("emissiveFactor", [0] * 3)) * ext.get("KHR_materials_emissive_strength", {}).get(
            "emissiveStrength", 1
        )
        licht = mat.get("emissie", {}).get(naam, (licht * mat.get("emissiefactor", {}).get(naam, 1)).tolist())
        w.update(
            kleur=kleur.tolist(),
            ruw=[ruw],
            metaaldeel=[metaal],
            glans=[a["glans"] if a.get("glans") is not None else glans],
            straling=licht,
            contrast=[a.get("contrast", 1)],
        )
        if naam in ("spot", "tribune_spotlens", "spot_licht"):
            w["spotlens"] = [1]
        for laag in ("lak", "vezels", "nerfvariatie"):
            if laag in a:
                sterkte = a[laag]
                if not 0 <= sterkte <= 1:
                    raise ValueError(f"{naam}: {laag} moet tussen 0 en 1 liggen")
                w[laag] = [sterkte]
        if a.get("opaalglas"):
            w["opaal"] = [1]
        clip = 0
        if m.get("alphaMode") in ("BLEND", "MASK") and "albedo" in t:
            t["alpha"] = t["albedo"]
            clip = m.get("alphaCutoff", 0.5)
        return {
            "kind": "zaal",
            "two_sided": True,
            "values": w,
            "textures": t,
            "clip": clip,
        }

    def vorm(self, i, schil=None, druk=None):
        mesh = self.g["meshes"][i]
        naam = f"/vorm{i}" + ("_schil" if schil else "")
        delen = []
        velden = {k: [] for k in ("points", "normals", "uv0", "indices")}
        if druk is not None:
            velden["uv1"] = []
        basis = eerste = 0
        for q in mesh["primitives"]:
            materiaal = self.g["materials"][q["material"]]["name"]
            if druk is not None and materiaal == self.profiel["materialen"]["stoelwapen"]:
                continue
            if schil is not None and materiaal in self.profiel["materialen"].get("verborgen", []):
                continue
            a = q["attributes"]
            p = self.lees(a["POSITION"])
            d = self.lees(q["indices"]).reshape(-1, 3)
            normaal = self.lees(a["NORMAL"])
            uv = self.lees(a["TEXCOORD_0"]) if "TEXCOORD_0" in a else np.zeros((len(p), 2), "<f4")
            if schil is not None:
                p, normaal, uv, d = splits(p, normaal, uv, d, self.profiel["schil"], schil)
            if not d.size:
                continue
            # Alleen gebruikte punten meenemen. Het ruwe HEAV-formaat draait de winding om.
            indices, lokaal = np.unique(d[:, [0, 2, 1]].ravel(), return_inverse=True)
            velden["points"].append(assen(p[indices]))
            velden["normals"].append(assen(normaal[indices]))
            velden["uv0"].append(uv[indices])
            if druk is not None:
                velden["uv1"].append(p[indices, 1:] @ druk[:2] + druk[2])
            velden["indices"].append((lokaal + basis).astype("<u4"))
            delen.append(
                {
                    "material": materiaal,
                    "first": eerste,
                    "count": d.size,
                    "casts_shadow": True,
                }
            )
            basis += len(indices)
            eerste += d.size
        if not delen:
            return None
        schrijf(
            self.map / (naam[1:] + ".heav"),
            "mesh",
            {"source": naam, "axes": "engine", "sections": delen},
            **{k: np.concatenate(v) for k, v in velden.items()},
        )
        return naam

    def wapen(self, i):
        # Het profiel geeft de Stoelpositie, het model de werkelijke rugleuning.
        mat = self.profiel["materialen"]
        delen = self.g["meshes"][i]["primitives"]
        namen = [self.g["materials"][d["material"]]["name"] for d in delen]
        naam = mat.get("stoelwapen")
        if naam not in namen:
            return None, None
        a = delen[namen.index(naam)]["attributes"]
        p = self.lees(a["POSITION"])
        druk = None
        if namen.count(naam) == 1 and "TEXCOORD_0" in a and len(mat["bekleding"]) == 1 and mat["bekleding"][0] in namen:
            druk = opdruk(p, self.lees(a["TEXCOORD_0"]))
        return ((p.min(0) + p.max(0)) / 2).tolist(), druk

    def onderdelen(self):
        s = self.profiel["schil"]
        stoelen = {"Stoel_{vak}_{rij}_{nummer}".format(**x["stoel"]): i for i, x in enumerate(self.profiel["stoelen"])}
        vormen = {}
        wapens = {}
        stoelvormen = {n["mesh"] for n in self.g["nodes"] if n.get("name") in stoelen and "mesh" in n}
        for n in self.g["nodes"]:
            if "children" in n or "matrix" in n:
                raise ValueError("Gebruik de vlakke GLB uit de Zaalexport")
            if "mesh" not in n:
                continue
            naam, i = n["name"], n["mesh"]
            if i in stoelvormen and i not in wapens:
                wapens[i] = self.wapen(i)
            wapen, druk = wapens.get(i, (None, None))
            vast = naam == "Zaal_Vast"
            if vast and any(k in n for k in ("rotation", "scale", "translation")):
                raise ValueError("Zaal_Vast moet in wereldcoördinaten staan")
            for deel in [False, True] if vast else [None]:
                if (i, deel) not in vormen:
                    vormen[i, deel] = self.vorm(i, deel, druk)
                vorm = vormen[i, deel]
                if vorm:
                    yield {
                        "vorm": vorm,
                        "schil": deel or naam.startswith(tuple(s.get("naamvoorvoegsels", []))),
                        "wapen": wapen if naam in stoelen else None,
                        "wapen_op_leer": druk is not None,
                        "stoel": stoelen.pop(naam, None),
                        "positie": n.get("translation", [0] * 3),
                        "draai": n.get("rotation", [0, 0, 0, 1]),
                        "schaal": n.get("scale", [1] * 3),
                    }
        if stoelen:
            raise ValueError(f"Ontbrekende Stoelen: {list(stoelen)}")


def schrijf_manifest(doel):
    """De sha256 van elk bestand in het pakket, voor `uitrol/controleer-zaal.sh`. Zonder `baked`: dat maakt de engine
    uit `raw`, en op een andere machine doet hij dat bij het eerste gebruik opnieuw."""
    bestanden = {}
    for pad in sorted(doel.rglob("*")):
        if pad.is_file() and pad.relative_to(doel).parts[0] != "baked":
            with pad.open("rb") as f:
                bestanden[pad.relative_to(doel).as_posix()] = hashlib.file_digest(f, "sha256").hexdigest()
    (doel / "manifest.json").write_text(json.dumps({"bestanden": bestanden}, indent=1) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bron", type=Path)
    parser.add_argument("doel", type=Path)
    parser.add_argument("--profiel", type=Path)
    parser.add_argument("--renderer", default="renderer-heaven")
    args = parser.parse_args()
    profiel = json.loads((args.profiel or args.bron / "zaal.json").read_text())
    pak = Pakket(args.bron, args.doel, profiel)
    args.doel.mkdir(parents=True, exist_ok=False)
    onderdelen = list(pak.onderdelen())
    materialen = {m["name"]: pak.materiaal(m) for m in pak.g["materials"]}
    if profiel.get("meerderheidsgetal"):
        im = Image.new("L", (512, 256))
        pen = ImageDraw.Draw(im)
        font = ImageFont.truetype("DejaVuSans-Bold.ttf", 250)
        pen.text((256, 128), str(profiel["meerderheid"]), font=font, anchor="mm", fill=255)
        pak.bewaar("/getal", im, "getal")
    kop = {
        "onderdelen": onderdelen,
        "materialen": materialen,
        "neutraal_stiksel": "albedo" in materialen.get(profiel["materialen"].get("naad"), {}).get("textures", {}),
        "texturen": sorted(pak.texturen),
        "lampen": json.loads((args.bron / "licht.json").read_text()),
    }
    schrijf(args.doel / "zaal.heav", "zaal", kop)
    (args.doel / "zaal.json").write_text(json.dumps(profiel))
    subprocess.run([args.renderer, "pak", args.doel], check=True)
    schrijf_manifest(args.doel)


if __name__ == "__main__":
    main()
