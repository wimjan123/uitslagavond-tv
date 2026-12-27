// Live 720p Preview & Live monitors (DaVinci Deck):
// - Onmiskenbaar onderscheid: links PREVIEW (VOLGENDE, groen) vs. rechts ON AIR / LIVE (rood)
// - Duidelijke statuspil in Preview: "KLAAR VOOR TAKE" (groen) vs. "Gelijk aan Live" (gedimd)
// - Laagchips onder Preview markeren precies wat er verandert bij Take ("Camera loopt door" vs "→ Q")
// - 1-klik vergroten, pop-out (/monitors), ▶ Test rit en versleepbare hoogte
import { LiveBeeld } from "../regie/LiveBeeld";
import { useEffect, useRef, useState } from "react";
import { Camera, ExternalLink, Layers, Map as KaartIcoon, Maximize2, Minimize2, Play, Sparkles, Table2 } from "lucide-react";
import { ietsKlaar, leesLagen } from "../regie/lagen";
import type { Beeld, Laagsoort } from "../regie/lagen";
import { openBeelden } from "../regie/losvenster";
import { CAMERA } from "../regie/take";
import { etherIsLeeg } from "../regie/uitzendmodus";
import { useBeelden, useRegie } from "../regie/regie";
import { Schets } from "../presets/Schets";
import { useSvgkaart } from "../regie/svgkaart";

type Losselaag = "stoelen" | "kaartbeeld" | "ar";
const LOS: Record<Losselaag, { Icoon: typeof Camera; actief: string; blijft: string; leeg: string }> = {
  stoelen: { Icoon: Sparkles, actief: "Stoelen actief", blijft: "Stoelen blijven", leeg: "Stoelen uit" },
  kaartbeeld: { Icoon: KaartIcoon, actief: "Kaartbeeld actief", blijft: "Kaartbeeld blijft", leeg: "Kaart neutraal" },
  ar: { Icoon: Table2, actief: "AR actief", blijft: "AR blijft", leeg: "Geen AR" },
};
// De middelste laag volgt de wereld van de camera: Stoelen in de Zaal, Kaartbeeld op de Kaart, AR in de Studio
const MIDDEN: Record<Beeld["wereld"], Losselaag> = { Zaal: "stoelen", Kaart: "kaartbeeld", Studio: "ar" };

const graphicLabel = (b: Beeld | undefined) => (b?.graphic ? [b.graphic.sjabloon, b.graphic.tekst].filter(Boolean).join(" · ") : null);

interface MonitorenProps {
  hoogte: number;
  opHoogte: (h: number) => void;
  popout?: boolean;
}

export function Monitoren({ hoogte, opHoogte, popout = false }: MonitorenProps) {
  const regie = useRegie();
  const beelden = useBeelden();
  const svgkaart = useSvgkaart(regie.sleutel);
  const stand = regie.stand?.stand;
  const [focus, setFocus] = useState<"geen" | "Voorbeeld" | "Ether">("geen");
  const [sleept, setSleept] = useState(false);
  const [fadeKey, setFadeKey] = useState(0);
  const laatsteFade = useRef<number>(0);

  useEffect(() => {
    const sinds = stand?.camera.overvloei_sinds ?? 0;
    if (sinds > 0 && laatsteFade.current > 0 && sinds !== laatsteFade.current) {
      setFadeKey((k) => k + 1);
    }
    if (sinds > 0) laatsteFade.current = sinds;
  }, [stand?.camera.overvloei_sinds]);

  function startSleep(e: React.PointerEvent) {
    e.preventDefault();
    const startY = e.clientY;
    const startH = hoogte;
    setSleept(true);
    const beweeg = (ev: PointerEvent) => {
      const maxH = Math.round(window.innerHeight * 0.68);
      const nieuw = Math.max(190, Math.min(maxH, startH + (ev.clientY - startY)));
      opHoogte(nieuw);
    };
    const klaar = () => {
      setSleept(false);
      window.removeEventListener("pointermove", beweeg);
      window.removeEventListener("pointerup", klaar);
    };
    window.addEventListener("pointermove", beweeg);
    window.addEventListener("pointerup", klaar);
  }


  const klaarVoorTake = ietsKlaar(stand);
  const lagen = stand && leesLagen(stand);
  const { volgende, live } = lagen ?? {};
  const verandert = (l: Laagsoort) => !!lagen?.verandert.includes(l);
  const pGraphic = graphicLabel(volgende);
  const lGraphic = graphicLabel(live);
  // wat Take buiten de wereld van de camera verandert, staat er ook bij, net als op de Take-knop
  const pMidden = (["stoelen", "kaartbeeld", "ar"] as const).filter((l) => l === MIDDEN[volgende?.wereld ?? "Zaal"] || verandert(l));
  const lMidden = MIDDEN[live?.wereld ?? "Zaal"];
  const lLaag = live?.[lMidden];
  const LiveIcoon = LOS[lMidden].Icoon;
  const ietsOpZender = !!stand && !etherIsLeeg(stand);

  const toonPreview = focus === "geen" || focus === "Voorbeeld";
  const toonLive = focus === "geen" || focus === "Ether";
  const fadeMs = stand?.camera.overvloei_ms ?? 600;

  return (
    <>
      <section
        className="monitoren-well"
        style={popout ? { flex: 1, height: "100%" } : { height: `${hoogte}px` }}
        aria-label="Preview en Live monitoren"
      >
        <div className={`monitoren-grid${focus !== "geen" ? " focus-one" : ""}`}>
          {toonPreview && (
            <div className={`monitor-card preview${klaarVoorTake ? "" : " synced"}`}>
              <div className="monitor-head">
                <div className="monitor-tally preview">
                  <span className={`dot ${klaarVoorTake ? "ok" : ""}`} />
                  <span>PREVIEW · VOLGENDE</span>
                  <span className={`chip ${klaarVoorTake ? "preview" : ""}`} style={{ height: 19, fontSize: 12, textTransform: "none", letterSpacing: 0 }}>
                    {klaarVoorTake ? "Klaar voor Take" : "Gelijk aan Live"}
                  </span>
                  {stand?.camera.oefenen && <span className="chip amber" style={{ height: 19, fontSize: 12 }}>Oefenen</span>}
                  {stand?.camera.opname && <span className="chip live" style={{ height: 19, fontSize: 12 }}>Opname</span>}
                </div>
                <div className="monitor-actions">
                  {verandert("camera") && volgende?.camera.isRit && (
                    <button
                      type="button"
                      className="btn sm preview"
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => void regie.stuur({ soort: "ProbeerInVoorbeeld", letter: volgende.camera.letter }, CAMERA)}
                      title="Camerarit proefdraaien in Preview (zonder Live te raken)"
                    >
                      <Play size={12} />
                      Test rit
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn icon sm ghost"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => setFocus((f) => (f === "Voorbeeld" ? "geen" : "Voorbeeld"))}
                    title={focus === "Voorbeeld" ? "Beide monitoren tonen" : "Preview vergroten"}
                  >
                    {focus === "Voorbeeld" ? <Minimize2 size={13} /> : <Maximize2 size={13} />}
                  </button>
                  {!popout && (
                    <button
                      type="button"
                      className="btn icon sm ghost"
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={openBeelden}
                      title="Monitoren openen in los venster"
                    >
                      <ExternalLink size={13} />
                    </button>
                  )}
                </div>
              </div>

              <div className="monitor-frame">
                {beelden.Voorbeeld ? (
                  <LiveBeeld monitor="Voorbeeld" className="monitor-img" alt="Preview 720p" />
                ) : stand?.klaar ? (
                  <div className="monitor-schets-wrap">
                    <Schets graphic={stand.klaar.graphic} kleuren={stand.stijl.kleuren} plattegrond={stand.zaalplattegrond} kaart={svgkaart} />
                  </div>
                ) : (
                  <div className="monitor-placeholder">
                    <span>Geen Preview-renderer verbonden</span>
                  </div>
                )}
              </div>

              <div className="monitor-layers">
                <span className={`layer-chip${verandert("camera") ? " staged" : " empty"}`} title={volgende?.camera.naam}>
                  <Camera size={12} />
                  <span className="layer-val">{verandert("camera") ? `→ ${volgende?.camera.naam}` : "Camera loopt door"}</span>
                </span>
                {pMidden.map((l) => {
                  const { Icoon, blijft, leeg } = LOS[l];
                  const naam = volgende?.[l]?.naam;
                  const label = naam ?? (verandert(l) ? leeg : blijft);
                  return (
                    <span key={l} className={`layer-chip${verandert(l) ? " staged" : naam ? "" : " empty"}`} title={label}>
                      <Icoon size={12} />
                      <span className="layer-val">{label}</span>
                    </span>
                  );
                })}
                <span className={`layer-chip${verandert("graphic") ? " staged" : " empty"}`} title={pGraphic ?? "Geen Graphic"}>
                  <Layers size={12} />
                  <span className="layer-val">
                    {pGraphic && !verandert("graphic") ? "Zelfde als Live" : (pGraphic ?? "Geen Graphic")}
                  </span>
                </span>
              </div>
            </div>
          )}

          {toonLive && (
            <div className={`monitor-card live${ietsOpZender ? " onair" : ""}`}>
              <div className="monitor-head">
                <div className="monitor-tally live">
                  <span className="dot live" />
                  <span>LIVE · OP ZENDER</span>
                  <span className={`chip ${ietsOpZender ? "live" : ""}`} style={{ height: 19, fontSize: 12, textTransform: "none", letterSpacing: 0 }}>
                    {!live?.voorop ? `Alleen ${live?.wereld ?? "Zaal"}` : live.voorop === "graphic" ? "Graphic actief" : LOS[live.voorop].actief}
                  </span>
                </div>
                <div className="monitor-actions">
                  <span className="mono" style={{ fontSize: 12, color: "var(--text-3)", marginRight: 2 }}>
                    {beelden.Ether ? "720p" : "Schets"}
                  </span>
                  <button
                    type="button"
                    className="btn icon sm ghost"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => setFocus((f) => (f === "Ether" ? "geen" : "Ether"))}
                    title={focus === "Ether" ? "Beide monitoren tonen" : "Live vergroten"}
                  >
                    {focus === "Ether" ? <Minimize2 size={13} /> : <Maximize2 size={13} />}
                  </button>
                </div>
              </div>

              <div className="monitor-frame">
                {beelden.Ether ? (
                  <LiveBeeld monitor="Ether" className="monitor-img" alt="Live 720p" />
                ) : stand?.ether ? (
                  <div className="monitor-schets-wrap">
                    <Schets graphic={stand.ether.graphic} kleuren={stand.ether.stijl.kleuren} plattegrond={stand.zaalplattegrond} kaart={svgkaart} />
                  </div>
                ) : (
                  <div className="monitor-placeholder">
                    <span>{live?.wereld ?? "Zaal"} live (geen Graphic)</span>
                  </div>
                )}
                {fadeKey > 0 && (
                  <div
                    key={fadeKey}
                    className="monitor-fade-flash active"
                    style={{ "--fade-ms": `${fadeMs}ms` } as React.CSSProperties}
                  />
                )}
              </div>

              <div className="monitor-layers">
                <span className="layer-chip onair" title={live?.camera.naam}>
                  <Camera size={12} />
                  <span className="layer-val">{live?.camera.naam ?? "Geen camera"}</span>
                </span>
                <span className={`layer-chip${lLaag ? " onair" : " empty"}`} title={lLaag?.naam ?? LOS[lMidden].leeg}>
                  <LiveIcoon size={12} />
                  <span className="layer-val">{lLaag?.naam ?? LOS[lMidden].leeg}</span>
                </span>
                <span className={`layer-chip${lGraphic ? " onair" : " empty"}`} title={lGraphic ?? "Geen Graphic live"}>
                  <Layers size={12} />
                  <span className="layer-val">{lGraphic ?? "Geen Graphic"}</span>
                </span>
              </div>
            </div>
          )}
        </div>
      </section>

      {!popout && (
        <div
          className={`deck-splitter${sleept ? " dragging" : ""}`}
          onPointerDown={startSleep}
          role="separator"
          aria-orientation="horizontal"
          aria-label="Hoogte monitoren aanpassen"
          title="Sleep om de grootte van Preview en Live aan te passen"
        />
      )}
    </>
  );
}
