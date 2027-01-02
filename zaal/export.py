"""Maakt van het Zaalmodel (zie zaal/README.md) de vlakke export voor `pak-heaven.py`. Start via `zaal/maak.sh`.

    blender -b --factory-startup <tweede-kamer>/blend/zaal.blend --python-exit-code 1 \
        --python zaal/export.py -- --uit <map> [--profiel <zaal.json>] [--alleen-draaien]

Schrijft in <map>:
    zaal.glb                 het model zonder Draco
    zaal.json                het zaalprofiel (ADR 0006)
    licht.json               de lampen: plek, richting, kleur en sterkte
    standpunten.json         de camera's uit het model, in de assen van glTF
    manifest.json            driehoeken, Stoelen, omgedraaide delen en de sha256 van elk bestand

Werkwijze: eerst per los onderdeel de normalen naar de ruimte draaien, dan alle vaste delen samenvoegen tot `Zaal_Vast`
in wereldcoördinaten, en de lampen op de sterkte uit het zaalprofiel zetten. Er wordt geen licht gebakken: de Renderer
rekent licht, schaduw en spiegelingen zelf uit. Blender rendert hier dus niets en heeft geen videokaart nodig.
"""
import importlib.util
import hashlib
import json
import math
import os
import re
import sys
import time

import bmesh
import bpy
import numpy as np
from mathutils import Vector

MODEL = os.path.dirname(os.path.dirname(bpy.data.filepath))
HIER = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HIER, MODEL]
from profiel import controleer_model, lees_profiel, schrijf_profiel  # noqa: E402

# Modelprojecten met gescande materialen kunnen die zelf voorbereiden voor glTF.
webexport = __import__("webexport") if importlib.util.find_spec("webexport") else None


def optie(naam, standaard=None):
    a = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if naam in a:
        i = a.index(naam)
        return a[i + 1] if i + 1 < len(a) and not a[i + 1].startswith("--") else True
    return standaard


UIT = os.path.abspath(optie("--uit", "uit"))
PROFIEL = lees_profiel(optie("--profiel", os.path.join(HIER, "tweede-kamer.json")))
EXPORT = PROFIEL.get("export", {})
STOEL = re.compile(r"Stoel_(\d+)_(\d+)_(\d+)$")
WARM = (1.0, 0.86, 0.68)

# Omdraaien met een ray cast: zo ver kijkt een vlak voor zich (een paar centimeter) en zo ver achter zich.
VOOR_M = 0.05
ACHTER_M = 0.05
NABIJ_M = 0.003
# Zoveel vlakken per los onderdeel doen mee (de grootste); genoeg voor een stem, snel genoeg voor 116.000 vlakken.
STEMMEN = 24
# Waar de ray cast niets beslist: kijk naar het midden van de zaal (zoals de proef), in Blender-coördinaten.
_x, _y, _z = EXPORT.get("normaal_midden", PROFIEL["vliegruimte"]["route_midden"])
MIDDEN = Vector((_x, -_z, _y))


def log(*a):
    print("[export]", *a, flush=True)


# --- UV: één laag voor de texturen --------------------------------------------------------------

def een_uv_laag():
    """Het zaalpakket kent één UV-laag. Alles wat een textuur nodig heeft gaat dus in `UVMap`: vlakken met een gescand
    materiaal nemen de coördinaten van `uv_scan` over. Daarna is `uv_scan` weg."""
    scan_mats = set()
    for m in bpy.data.materials:
        if m.use_nodes:
            for n in m.node_tree.nodes:
                if n.type == "UVMAP" and webexport is not None and n.uv_map == webexport.UVSET:
                    n.uv_map = "UVMap"
                    scan_mats.add(m.name)
    for me in bpy.data.meshes:
        if not me.users:
            continue
        lagen = me.uv_layers
        if "UVMap" not in lagen:
            if len(lagen):
                lagen[0].name = "UVMap"
            else:
                lagen.new(name="UVMap")
        scan = lagen.get(webexport.UVSET) if webexport is not None else None
        if scan is not None:
            P, L = len(me.polygons), len(me.loops)
            mi = np.empty(P, np.int32)
            me.polygons.foreach_get("material_index", mi)
            start = np.empty(P, np.int32)
            me.polygons.foreach_get("loop_start", start)
            per_vlak = np.diff(np.append(start, L))
            vlak_van_loop = np.repeat(np.arange(P), per_vlak)
            heeft = np.array([bool(m and m.name in scan_mats) for m in me.materials] + [False])
            kies = heeft[np.minimum(mi, len(me.materials))][vlak_van_loop]
            a = np.empty(L * 2, np.float32)
            b = np.empty(L * 2, np.float32)
            lagen["UVMap"].data.foreach_get("uv", a)
            scan.data.foreach_get("uv", b)
            a, b = a.reshape(L, 2), b.reshape(L, 2)
            a[kies] = b[kies]
            lagen["UVMap"].data.foreach_set("uv", a.ravel())
        for laag in [l for l in lagen if l.name != "UVMap"]:
            lagen.remove(laag)
        lagen["UVMap"].active_render = True


# --- normalen naar de ruimte draaien -----------------------------------------------------------

def eilanden(bm):
    """Losse onderdelen van een mesh: groepen vlakken die via randen aan elkaar zitten."""
    gezien = set()
    for f in bm.faces:
        if f.index in gezien:
            continue
        stapel, deel = [f], []
        gezien.add(f.index)
        while stapel:
            g = stapel.pop()
            deel.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h.index not in gezien:
                        gezien.add(h.index)
                        stapel.append(h)
        yield deel


def materiaal_van(obj, vlak):
    me = obj.data
    if vlak < 0 or vlak >= len(me.polygons):
        return None
    i = me.polygons[vlak].material_index
    return obj.material_slots[i].material if i < len(obj.material_slots) else None


class Kijker:
    """Ray casts door de hele scène, in wereldcoördinaten."""

    def __init__(self):
        self.dg = bpy.context.evaluated_depsgraph_get()
        self.scene = bpy.context.scene

    def raakt(self, obj, eigen, eigen_mat, punt, richting, afstand):
        """Raakt een straal vanaf `punt` binnen `afstand` iets dat niet bij dit losse onderdeel hoort?
        Geeft (geraakt, ander_materiaal)."""
        # Wat binnen een paar millimeter ligt telt niet: dat is een vlak dat ertegenaan of erop ligt, zoals het
        # houten blad rond een leren inleg. Een holte achter een paneel (14 mm bij de interruptiebalk) telt wel.
        start = punt + richting * NABIJ_M
        over = afstand - NABIJ_M
        while over > 0:
            hit, plek, _n, vlak, raak, _m = self.scene.ray_cast(self.dg, start, richting, distance=over)
            if not hit:
                return False, False
            raak = raak.original
            if raak == obj and vlak in eigen:
                # zichzelf (een gebogen deel): verder kijken
                stap = (plek - start).length + 1e-4
                start = plek + richting * 1e-4
                over -= stap
                continue
            return True, materiaal_van(raak, vlak) != eigen_mat
        return False, False


def oordeel(kijker, obj, deel, mw, nw):
    """Wijst dit losse onderdeel de verkeerde kant op?

    Een gesloten vorm (elke rand hoort bij twee vlakken) draait om als zijn inhoud negatief is: binnenstebuiten.
    Voor een open vlak eerst de ray cast (besluit #8): raakt de voorkant binnen een paar centimeter ander materiaal en
    is de achterkant vrij, dan omdraaien; andersom, dan zo laten. Beslist de ray cast niet (beide vrij of beide dicht),
    dan de regel uit de proef: omdraaien als het vlak van het midden van de zaal af wijst.
    Geeft ("draai" | "laat", "inhoud" | "ray" | "midden")."""
    if all(len(e.link_faces) == 2 for f in deel for e in f.edges):
        v = 0.0
        for f in deel:
            p = [l.vert.co for l in f.loops]
            for i in range(1, len(p) - 1):
                v += p[0].dot(p[i].cross(p[i + 1]))
        return ("draai" if v < 0 else "laat"), "inhoud"
    eigen = {f.index for f in deel}
    grootste = sorted(deel, key=lambda f: f.calc_area(), reverse=True)[:STEMMEN]
    draai = laat = totaal = 0.0
    for f in grootste:
        a = f.calc_area()
        if a <= 0:
            continue
        mat = obj.material_slots[f.material_index].material if f.material_index < len(obj.material_slots) else None
        c = mw @ f.calc_center_median()
        n = (nw @ f.normal).normalized()
        voor, voor_ander = kijker.raakt(obj, eigen, mat, c, n, VOOR_M)
        achter, achter_ander = kijker.raakt(obj, eigen, mat, c, -n, ACHTER_M)
        totaal += a
        if voor and voor_ander and not achter:
            draai += a
        elif achter and achter_ander and not voor:
            laat += a
    if totaal > 0 and draai / totaal > 0.5:
        return "draai", "ray"
    if totaal > 0 and laat / totaal > 0.5:
        return "laat", "ray"
    som = opp = 0.0
    for f in deel:
        a = f.calc_area()
        c = mw @ f.calc_center_median()
        n = (nw @ f.normal).normalized()
        som += a * n.dot((MIDDEN - c).normalized())
        opp += a
    return ("draai" if opp > 0 and som / opp < -0.2 else "laat"), "midden"


def draai_naar_ruimte(objecten):
    """Het model rekent op tweezijdige vlakken: sommige panelen wijzen met hun voorkant een holte of de muur in, en dan
    klopt de richting van het licht niet. Daarom per los onderdeel beslissen en zo nodig omdraaien. Geeft een telling per reden en de
    lijst omgedraaide onderdelen."""
    kijker = Kijker()
    telling = {}
    omgedraaid = []
    for o in objecten:
        mw = o.matrix_world
        nw = mw.to_3x3().inverted().transposed()
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bm.faces.ensure_lookup_table()
        draaien = []
        for deel in eilanden(bm):
            besluit, reden = oordeel(kijker, o, deel, mw, nw)
            telling[besluit + "/" + reden] = telling.get(besluit + "/" + reden, 0) + 1
            if besluit == "draai":
                draaien.extend(deel)
                mats = sorted({o.material_slots[f.material_index].material.name for f in deel
                               if f.material_index < len(o.material_slots) and o.material_slots[f.material_index].material})
                omgedraaid.append(dict(object=o.name, vlakken=len(deel), reden=reden, materialen=mats))
        if draaien:
            bmesh.ops.reverse_faces(bm, faces=draaien)
            bm.to_mesh(o.data)
            o.data.update()
        bm.free()
    return telling, omgedraaid


# --- vaste delen samenvoegen ---------------------------------------------------------------------

def vaste_objecten():
    """Elk zichtbaar object met een eigen mesh. Kopieën (Stoelen, lampen, microfoons) blijven los."""
    return [o for o in bpy.context.scene.objects
            if o.type == "MESH" and o.data.users == 1 and not o.hide_render and not STOEL.match(o.name)]


def vast_samenvoegen(vast):
    for o in bpy.context.scene.objects:
        o.select_set(False)
    vl = bpy.context.view_layer
    for o in vast:
        o.hide_set(False)
        o.select_set(True)
    vl.objects.active = vast[0]
    bpy.ops.object.join()
    z = vl.objects.active
    z.name = z.data.name = "Zaal_Vast"
    # `pak-heaven.py` leest de punten van Zaal_Vast als wereldcoördinaten
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    z.data.calc_loop_triangles()
    log("Zaal_Vast", len(z.data.loop_triangles), "driehoeken")
    return z


# --- lampen (zoals foto.py bij het model) ---------------------------------------------------------

def lamp(naam, loc, watt, kegel, zacht, blend):
    ld = bpy.data.lights.new(naam, "SPOT")
    ld.energy, ld.color = watt, WARM
    ld.spot_size, ld.spot_blend, ld.shadow_soft_size = kegel, blend, zacht
    o = bpy.data.objects.new(naam, ld)
    o.location = loc
    bpy.context.scene.collection.objects.link(o)
    return o


def onderkant(o):
    return o.location.x, o.location.y, o.location.z + min(c[2] for c in o.bound_box)


def zet_lampen():
    """Dezelfde lichtbronnen en sterktes als de foto's bij het model: de lampen uit het model op de sterkte uit het
    profiel, een spot onder elk armatuur van `export.baklampen` en het stralende daglicht."""
    schaal = EXPORT.get("lichtschalen", {})
    aanpassingen = EXPORT.get("lichtinstellingen", {})
    for o in list(bpy.data.objects):
        if o.type != "LIGHT":
            continue
        for naam, f in schaal.items():
            if o.name.startswith(naam):
                o.data.energy *= f
        for naam, instellingen in aanpassingen.items():
            if o.name == naam or (naam.endswith("*") and o.name.startswith(naam[:-1])):
                if "max_kegel" in instellingen:
                    o.data.spot_size = min(o.data.spot_size, instellingen["max_kegel"])
                if "spreiding" in instellingen:
                    o.data.spread = instellingen["spreiding"]
    n = 0
    for o in list(bpy.data.objects):
        for regel in EXPORT.get("baklampen", []):
            if re.fullmatch(regel["patroon"], o.name):
                x, y, z = onderkant(o)
                lamp("Bak" + o.name, (x, y, z - regel["afstand"]), regel["watt"],
                     regel["kegel"], regel["zacht"], regel["blend"])
                n += 1
    hemel = EXPORT.get("emissie")
    if hemel and (materiaal := bpy.data.materials.get(hemel["materiaal"])):
        b = materiaal.node_tree.nodes["Principled BSDF"]
        b.inputs["Emission Color"].default_value = hemel["kleur"]
        b.inputs["Emission Strength"].default_value = hemel["sterkte"]
    log("lampen onder armaturen", n)


def naar_gltf(v):
    """Blender (x, y, z) met z omhoog naar glTF (x, z, -y) met y omhoog."""
    return [v[0], v[2], -v[1]]


def lichtlijst():
    """Alle lampen voor de Renderer. `lumen` is Blender-watt voor een puntbron; een vlak licht (AREA) straalt naar één
    kant, dus vier keer zo sterk recht onder zich."""
    # Ook de zojuist toegevoegde spots moeten hun wereldmatrix al hebben.
    # Zonder deze stap krijgen ze bij een headless export allemaal (0, 0, 0).
    bpy.context.view_layer.update()
    uit = []
    for o in bpy.data.objects:
        if o.type != "LIGHT" or o.data.energy <= 0:
            continue
        d = o.data
        assen = o.matrix_world.to_3x3()
        r = assen @ Vector((0, 0, -1))
        kegel = d.spot_size if d.type == "SPOT" else (getattr(d, "spread", math.pi) if d.type == "AREA" else math.pi)
        uit.append(dict(naam=o.name, soort=d.type, positie=naar_gltf(o.matrix_world.translation), richting=naar_gltf(r),
                        lumen=d.energy * (4.0 if d.type == "AREA" else 1.0), kleur=list(d.color), kegel=kegel,
                        zacht=getattr(d, "spot_blend", 0.0)))
        if d.type == "AREA":
            hoogte = d.size_y if d.shape in ("RECTANGLE", "ELLIPSE") else d.size
            uit[-1]["vlak"] = [naar_gltf(assen @ Vector((d.size / 2, 0, 0))),
                               naar_gltf(assen @ Vector((0, -hoogte / 2, 0)))]
        elif d.type in ("POINT", "SPOT"):
            uit[-1]["straal"] = d.shadow_soft_size
        # Hulplampen voor teruggekaatst licht mogen geen tweede lichtbron in de lak tekenen.
        if o.name in EXPORT.get("indirect", []):
            uit[-1]["indirect"] = True
    return uit


def stoelen():
    return sorted((o for o in bpy.context.scene.objects if o.type == "MESH" and STOEL.match(o.name)),
                  key=lambda o: o.name)


# --- Standpunten -------------------------------------------------------------------------------

def standpunten():
    uit = []
    for o in bpy.data.objects:
        if o.type != "CAMERA":
            continue
        q = o.matrix_world.to_quaternion()
        # een draaiing om Blender-as (x, y, z) wordt een draaiing om glTF-as (x, z, -y)
        uit.append(dict(naam=o.name.removeprefix("Cam_"), positie=naar_gltf(o.matrix_world.translation),
                        rotatie_xyzw=[q.x, q.z, -q.y, q.w], lens_mm=o.data.lens, sensor_mm=o.data.sensor_width))
    return uit


# --- export ------------------------------------------------------------------------------------

def sha256(pad):
    h = hashlib.sha256()
    with open(pad, "rb") as f:
        for blok in iter(lambda: f.read(1 << 20), b""):
            h.update(blok)
    return h.hexdigest()


BESTANDEN = ("zaal.glb", "zaal.json", "licht.json", "standpunten.json")


def main():
    os.makedirs(UIT, exist_ok=True)
    if webexport is not None:
        klaar = webexport.maak_materialen()
        log("gescande materialen", sorted(klaar))
        webexport.maak_uvs(klaar)
    een_uv_laag()
    controleer_model(PROFIEL, (stoel.name for stoel in stoelen()))
    vast = vaste_objecten()
    log("vaste objecten", len(vast))
    t = time.time()
    if EXPORT.get("draai_normalen", True):
        telling, omgedraaid = draai_naar_ruimte(vast)
        log("losse onderdelen per besluit", telling, "in", round(time.time() - t, 1), "s")
    else:
        telling, omgedraaid = {}, []
        log("normalen draaien overgeslagen (export.draai_normalen=false)")
    for d in omgedraaid:
        if any(m.startswith("middenvak") for m in d["materialen"]):
            log("omgedraaid", d)
    info = dict(omgedraaid=dict(telling=telling, onderdelen=omgedraaid))
    if optie("--alleen-draaien"):
        json.dump(info, open(os.path.join(UIT, "omgedraaid.json"), "w"), indent=1)
        return
    vast_samenvoegen(vast)
    zet_lampen()
    json.dump(standpunten(), open(os.path.join(UIT, "standpunten.json"), "w"), indent=1)
    json.dump(lichtlijst(), open(os.path.join(UIT, "licht.json"), "w"), indent=1)
    for o in list(bpy.data.objects):
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    glb = os.path.join(UIT, "zaal.glb")
    bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", export_apply=True, export_yup=True,
                              export_cameras=False, export_lights=False, export_tangents=True,
                              export_image_format="JPEG", export_jpeg_quality=88,
                              export_draco_mesh_compression_enable=False)
    schrijf_profiel(PROFIEL, UIT)
    stoelnamen = [o.name for o in stoelen()]
    driehoeken = 0
    for o in bpy.data.objects:
        o.data.calc_loop_triangles()
        driehoeken += len(o.data.loop_triangles)
    info.update(glb_mb=round(os.path.getsize(glb) / 1e6, 2), driehoeken=driehoeken, stoelen=len(stoelnamen),
                stoel_meshes=len({bpy.data.objects[s].data.name for s in stoelnamen}), objecten=len(bpy.data.objects),
                blender=bpy.app.version_string,
                bestanden={n: sha256(os.path.join(UIT, n)) for n in BESTANDEN})
    json.dump(info, open(os.path.join(UIT, "manifest.json"), "w"), indent=1)
    log("klaar", {k: v for k, v in info.items() if k != "omgedraaid"})


main()
