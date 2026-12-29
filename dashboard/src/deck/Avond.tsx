import { kan, zetKeuzeKlaar, type Klaarzetten } from "../regie/take";
import { leesOnderzoek } from "../regie/onderzoek";
import { LiveBeeld } from "../regie/LiveBeeld";
import { useState, type ReactNode } from "react";
import { duidingKeuzes } from "../regie/keuzes";
import { useRegie, type RegieOpdracht } from "../regie/regie";
import type { Stand } from "../typen/Stand";
import type { Graphic } from "../typen/Graphic";
import type { Analysekeuze } from "../typen/Analysekeuze";
import type { Geluid } from "../typen/Geluid";
import { graphicTekst } from "../graphic";
import { hoogsteSet, onderdelen, setsIn, vergelijkingenVoorPartij } from "../cijfers/onderdelen";
import { proef, contrast, verwisselbaar, zichten, type Zicht } from "../regie/kleurproef";
import "./avond.css";

function bron(g?: Graphic) {
  if (g?.sjabloon === "Analyse") return g.beeld?.regel;
  const set = g && "cijfers" in g ? g.cijfers?.set : undefined;
  if (!set) return "";
  return [set.label, set.bron, set.tijd].filter(Boolean).join(" · ");
}

export function Presentator() {
  const regie = useRegie();
  const s = regie.stand?.stand;
  if (!s || regie.staat !== "verbonden") return <main className="presentator">Wachten op verbinding</main>;
  const terug = s.avond.momenten.find((m) => m.nummer === s.avond.wand);
  const nu = s.ether?.graphic;
  const volgende = s.klaar?.graphic;
  const waar = s.klaar_ar;
  return (
    <main className="presentator">
      <strong>In beeld</strong>
      <h1>
        {s.avond.ether?.inhoud.kop ??
          (s.ether_ar && "provincie" in s.ether_ar ? onderdelen[s.ether_ar.provincie].naam : s.ether_ar?.soort) ??
          (nu ? graphicTekst(nu) : s.camera.standpunt)}
      </h1>
      <p>{s.avond.ether?.inhoud.onder ?? bron(nu)}</p>
      <strong>Straks</strong>
      <h2>
        {s.avond.klaar?.inhoud.kop ??
          (waar && "provincie" in waar
            ? onderdelen[waar.provincie].naam
            : (waar?.soort ?? (volgende ? graphicTekst(volgende) : "Wacht op de regie")))}
      </h2>
      <p>{s.avond.klaar?.inhoud.onder ?? bron(volgende)}</p>
      {terug && <p>Wand · {terug.inhoud.kop}</p>}
      <aside>{s.avond.aanwijzing}</aside>
    </main>
  );
}

export function Avond({ compact = false, children }: { compact?: boolean; children?: ReactNode }) {
  const s = useRegie().stand?.stand;
  return s ? <Werkruimte key={s.uitzendmodus} s={s} compact={compact}>{children}</Werkruimte> : null;
}

function Werkruimte({ s, compact, children }: { s: Stand; compact: boolean; children?: ReactNode }) {
  const regie = useRegie();
  const ps = s.uitzendmodus === "ProvincialeStaten";
  const kamer = ps ? "EersteKamer" : "TweedeKamer";
  const sets = setsIn(s.cijfers, kamer);
  const actueel = sets.filter((t) => !t.historisch && Object.values(t.zetels).some((n) => n > 0));
  const [gekozen, kies] = useState("");
  const cijfers =
    actueel.find((t) => t.id === gekozen) ?? actueel.find((t) => t.soort === "doorrekening") ?? hoogsteSet(actueel);
  const set = cijfers?.id ?? "";
  const opties = vergelijkingenVoorPartij(sets, set);
  const [vergelijk, zetVergelijk] = useState("");
  const tegen = opties.find((t) => t.id === vergelijk)?.id ?? opties[0]?.id ?? "";
  const lijst = s.cijfers.partijen.filter((p) => !p.fractie_zonder_lijst);
  const [sleutel, zetPartij] = useState("");
  const partij =
    lijst.find((p) => p.sleutel === sleutel)?.sleutel ?? lijst.find((p) => cijfers?.zetels[p.sleutel])?.sleutel ?? "";
  const heeftMarge = cijfers?.bron &&
    ["peiling", "exitpoll", "prognose", "doorrekening"].includes(cijfers.soort) &&
    (cijfers.info?.kwantielen?.[partij] || cijfers.info?.marges?.[partij] != null);
  const [groep, zetGroep] = useState<string[]>([]);
  const partijen = groep.filter((p) => (cijfers?.zetels[p] ?? 0) > 0);
  const [naam, zetNaam] = useState("");
  const [kop, zetKop] = useState("");
  const [tekst, zetTekst] = useState(s.avond.aanwijzing);
  const [gemeenten, zetGemeenten] = useState("");
  const codes = gemeenten.toUpperCase().split(/[, ]+/).filter(Boolean);
  const [zicht, zetZicht] = useState<Zicht>("Normaal");
  const [tab, kiesTab] = useState("Uitslag");
  const [bericht, meld] = useState("");
  const speelt = s.avond.speelt_sinds != null;
  const [moment, zetMoment] = useState(0);
  const [camera, zetCamera] = useState("");
  const [geluid, stelIn] = useState<Geluid>({ ...s.avond.geluid, poort: s.avond.geluid.poort || 9000 });
  const stuur = async (opdracht: RegieOpdracht, resultaat = "") => {
    const a = await regie.stuur(opdracht, "duiding");
    meld(a.uitgevoerd ? resultaat : "");
  };
  const bereidVoor = (keuze: Klaarzetten) => {
    meld("");
    void zetKeuzeKlaar(regie, keuze, "duiding");
  };
  const klaar = (keuze: Analysekeuze) =>
    bereidVoor({ soort: "KiesGraphic", graphic: { sjabloon: "Analyse", keuze } });
  const bewaar = (vraag: string, naam: string) =>
    void stuur(
      {
        soort: "BewaarPresetUitgebreid",
        naam,
        graphic: { sjabloon: "Titelkaart", kop: vraag, regel: "" },
        standpunt: "A",
        stoelbeeld: { bron: { soort: "Uit" }, overgang: { vorm: "Vervagen", duur_ms: 3200, opbouw: "Samen" } },
      },
      "Preset bewaard",
    );
  const o = s.avond.onderzoek;
  const beelden = s.avond.momenten;
  const geselecteerd = beelden.find((m) => m.nummer === moment) ?? beelden.at(-1);
  const toon = (nummer: number | null) => void stuur({ soort: "WandTerugblik", nummer });
  const wand = s.videowand;
  const provincie = s.standpunten.find((p) => p.letter === wand?.standpunt)?.provincie;
  const cameras = s.standpunten.filter((p) => p.wereld === "Studio" && p.letter.startsWith("studio-"));
  const vanWand = (partij: string | null, balk = false) =>
    wand && bereidVoor({ soort: "WandNaarVoorbeeld", standpunt: camera, partij, balk, sinds: wand.sinds });
  const kleur = s.stijl.kleuren;
  const proefkleuren = lijst
    .filter((p) => cijfers?.zetels[p.sleutel])
    .map((p) => ({ ...p, staal: proef(p.kleur, zicht) }));
  const tabs = ["Uitslag", "Coalities", ...(ps ? ["Gemeenten"] : [])];
  if (!compact) tabs.push("Presentator", "Terugblik", "Geluid", "Kleurproef");
  const selectie = (
    <div className="avond-groep">
      {lijst
        .filter((p) => cijfers?.zetels[p.sleutel])
        .map((p) => (
          <button
            key={p.sleutel}
            aria-pressed={partijen.includes(p.sleutel)}
            onClick={() =>
              zetGroep(
                partijen.includes(p.sleutel) ? partijen.filter((k) => k !== p.sleutel) : [...partijen, p.sleutel],
              )
            }
          >
            {p.kort} · {cijfers?.zetels[p.sleutel]}
          </button>
        ))}
    </div>
  );
  return (
    <section className={compact ? "avond compact" : "avond"} onClick={(e) => {
      if (compact && e.detail > 0 && e.target instanceof HTMLButtonElement) e.target.blur();
    }}>
      <nav aria-label="Duiding">
        {tabs.map((t) => (
          <button
            key={t}
            aria-pressed={t === tab}
            onClick={() => {
              kiesTab(t);
              meld("");
            }}
          >
            {t}
          </button>
        ))}
      </nav>
      {tab === "Uitslag" && children}
      <div className="avond-inhoud">
        <div role="status">{regie.melding?.bij === "duiding" ? regie.melding.tekst : bericht}</div>
        {["Uitslag", "Coalities", "Kleurproef"].includes(tab) && (
          <div className="avond-keuze">
            <label>
              {onderdelen[kamer].naam}
              <select value={set} onChange={(e) => kies(e.target.value)}>
                {!set && <option value="">Nog geen zetels</option>}
                {actueel.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.label} {t.tijd}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Partij uitgelicht
              <select value={partij} onChange={(e) => zetPartij(e.target.value)}>
                {lijst.map((p) => (
                  <option key={p.sleutel} value={p.sleutel}>
                    {p.kort}
                  </option>
                ))}
              </select>
            </label>
            <span>{cijfers?.bron}</span>
          </div>
        )}
        {tab === "Uitslag" && (
          <div className="avond-grid">
            {!compact && ps && (
              <article>
                <h3>Eerste Kamer</h3>
                {duidingKeuzes(s).map((k) => (
                  <button key={k.id} title={k.uitleg} onClick={() => bereidVoor(k.opdracht)}>{k.naam}</button>
                ))}
              </article>
            )}
            <article>
              <h3>{compact ? "Onzekerheidsmarge" : "Partij uitgelicht"}</h3>
              {!compact && (
                <>
                  <label>
                    Eerdere verkiezing of verwachting
                    <select value={tegen} onChange={(e) => zetVergelijk(e.target.value)}>
                      {!tegen && <option value="">Geen vergelijking beschikbaar</option>}
                      {opties.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button
                    disabled={!tegen || !partij || cijfers?.zetels[partij] == null}
                    onClick={() => klaar({ beeld: "Vergelijk", set, tegen, partij })}
                  >
                    Vergelijking klaarzetten
                  </button>
                </>
              )}
              {compact && !heeftMarge && <p>Geen marge bekend voor deze partij.</p>}
              {heeftMarge && (
                <button onClick={() => klaar({ beeld: "Marge", set, partij })}>Onzekerheidsmarge klaarzetten</button>
              )}
              {!ps && (
                <button
                  disabled={
                    !cijfers?.info?.volledig ||
                    !cijfers.stemmen ||
                    !cijfers.bron ||
                    !["tussenstand", "voorlopige_uitslag", "uitslag"].includes(cijfers.soort)
                  }
                  onClick={() => klaar({ beeld: "Restzetel", set })}
                >
                  Laatste restzetel klaarzetten
                </button>
              )}
            </article>
            {!compact && (
              <article>
                <h3>Rust in de Zaal</h3>
                <p>De kleuren verdwijnen na Take. De regie bepaalt wanneer de uitslag volgt.</p>
                <button onClick={() => bewaar("Exitpoll", "Aanloop exitpoll")}>Bewaar aanloop exitpoll</button>
                <label>
                  Vraag voor de tussenuren
                  <input value={kop} maxLength={70} onChange={(e) => zetKop(e.target.value)} />
                </label>
                <button disabled={!kop.trim()} onClick={() => bewaar(kop.trim(), "Tussenstand · " + kop.slice(0, 24))}>
                  Bewaar stille preset
                </button>
              </article>
            )}
            <article>
              <h3>{compact ? "Kiezersstromen" : "Kiezersonderzoek"}</h3>
              {!compact && (
                <label>
                  Onderzoeksbestand in JSON
                  <input
                    type="file"
                    accept=".json"
                    onChange={async (e) => {
                      const f = e.target.files?.[0];
                      if (!f) return;
                      e.target.value = "";
                      try {
                        if (f.size > 512000) throw Error();
                        const onderzoek = leesOnderzoek(await f.text());
                        await stuur({ soort: "LeesOnderzoek", onderzoek }, "Onderzoek geladen");
                      } catch {
                        meld("Controleer het JSON-bestand en de stromen. Maximaal 500 kB.");
                      }
                    }}
                  />
                </label>
              )}
              {compact && !o && <p>Laad het onderzoek bij Voorbereiden › Duiding.</p>}
              {o && (
                <p>
                  {o.bron} · {o.datum} · {o.methode}
                </p>
              )}
              {o?.stromen.some(([a, b]) => a === partij || b === partij) && (
                <button onClick={() => klaar({ beeld: "Stromen", partij })}>Nettostromen klaarzetten</button>
              )}
            </article>
            {!compact && (
              <article>
                <h3>Correctie in de Ether</h3>
                <p>Werkt de getoonde uitslag direct bij met het label Correctie en de vorige aantallen.</p>
                <button
                  className="direct"
                  disabled={!kan("Bijwerken", s)}
                  onClick={() => void stuur({ soort: "Corrigeer" }, "Gecorrigeerd")}
                >
                  Correctie live zetten
                </button>
              </article>
            )}
          </div>
        )}
        {tab === "Coalities" && (
          <article>
            <h3>Welke combinaties halen de meerderheid?</h3>
            <p>Kies de partijen die mogen meedoen. Een minimale meerderheid verdwijnt zodra één partij afvalt.</p>
            {selectie}
            <button
              disabled={!partijen.includes(partij)}
              onClick={() => klaar({ beeld: "Sleutelpartij", set, partij, partijen })}
            >
              Sleutelpartij klaarzetten
            </button>
            {o?.assen && partijen.length > 1 && partijen.every((p) => o.posities[p]) && (
              <button onClick={() => klaar({ beeld: "Coalitiekaart", partijen })}>Coalitiekaart klaarzetten</button>
            )}
            <label>
              Naam van het politieke blok
              <input value={naam} maxLength={40} onChange={(e) => zetNaam(e.target.value)} />
            </label>
            <button
              disabled={!naam.trim() || !partijen.length}
              onClick={() => klaar({ beeld: "Blok", set, naam, partijen })}
            >
              Zetels van het blok klaarzetten
            </button>
          </article>
        )}
        {tab === "Gemeenten" && (
          <article>
            <h3>Gemeenten vergelijken</h3>
            {!compact && s.avond.wandkaart && (
              <button onClick={() => void stuur({ soort: "WandStemmenkaart", hoogte: null })}>Herstel de gewone kaart op de Videowand</button>
            )}
            <label>
              Eén of twee gemeentecodes
              <input placeholder="GM0014" value={gemeenten} onChange={(e) => zetGemeenten(e.target.value)} />
            </label>
            <button disabled={!codes.length || codes.length > 2} onClick={() => klaar({ beeld: "Gemeenten", codes })}>
              Gemeenten klaarzetten
            </button>
          </article>
        )}
        {tab === "Presentator" && (
          <article>
            <h3>Presentatormonitor</h3>
            <a target="_blank" rel="noreferrer" href="/presentator">
              Open de monitor
            </a>
            <label>
              Alleen voor de presentator
              <input value={tekst} maxLength={200} onChange={(e) => zetTekst(e.target.value)} />
            </label>
            <button onClick={() => void stuur({ soort: "GeefAanwijzing", tekst })}>Aanwijzing tonen</button>
            <button
              onClick={() => {
                zetTekst("");
                void stuur({ soort: "GeefAanwijzing", tekst: "" });
              }}
            >
              Wissen
            </button>
            {ps && (
              <>
                <h3>Van Videowand naar Voorbeeld</h3>
                <p>Controleer het Voorbeeld. Alleen een camera met een ingemeten plek toont het compacte paneel.</p>
                <label>
                  Studiocamera
                  <select value={camera} onChange={(e) => zetCamera(e.target.value)}>
                    <option value="">Kies een camera</option>
                    {cameras.map((p) => (
                      <option key={p.letter} value={p.letter}>
                        {p.naam}
                      </option>
                    ))}
                  </select>
                </label>
                <button disabled={!camera || !provincie} onClick={() => vanWand(null)}>
                  {provincie ? onderdelen[provincie].naam : "Kies een provincie op de wand"} naar Voorbeeld
                </button>
                {wand?.partijen?.map((p) => (
                  <button key={p} disabled={!camera} onClick={() => vanWand(p)}>
                    {p} naar Voorbeeld
                  </button>
                ))}
                {wand?.zetelbalk && <button onClick={() => vanWand(null, true)}>Zetelbalk naar Voorbeeld</button>}
                <button
                  disabled={wand?.aanraking_vergrendeld}
                  onClick={(e) => {
                    const v = e.currentTarget.getBoundingClientRect();
                    void stuur({
                      soort: "WijsAan",
                      x: Math.round(((e.clientX - v.x) / v.width) * 1920),
                      y: Math.round(((e.clientY - v.y) / v.height) * 1080),
                    });
                  }}
                  className="wijs"
                  aria-label="Wijs kort een plek op de wand aan"
                >
                  <LiveBeeld monitor="Videowand" />
                </button>
              </>
            )}
          </article>
        )}
        {tab === "Terugblik" && (
          <article>
            <h3>Vrijgegeven uitslagen</h3>
            <p>{beelden.find((m) => m.nummer === s.avond.wand)?.inhoud.kop ?? "De wand toont de actuele stand"}</p>
            <label>
              Moment
              <select
                value={geselecteerd?.nummer ?? ""}
                onChange={(e) => {
                  zetMoment(Number(e.target.value));
                }}
              >
                {beelden.map((m) => (
                  <option key={m.nummer} value={m.nummer}>
                    {m.wand ? "Wand" : "Ether"} · {m.inhoud.kop} · #{m.nummer}
                  </option>
                ))}
              </select>
            </label>
            {geselecteerd && (
              <>
                <button
                  onClick={() => {
                    toon(geselecteerd.nummer);
                  }}
                >
                  Op de wand
                </button>
                <button
                  onClick={() =>
                    void stuur({
                      soort: "SpeelTerugblik",
                      vanaf: speelt ? null : geselecteerd === beelden.at(-1) ? beelden[0].nummer : geselecteerd.nummer,
                    })
                  }
                >
                  {speelt ? "Pauze" : "Afspelen"}
                </button>
                <button
                  onClick={() => {
                    toon(null);
                  }}
                >
                  Nu
                </button>
                <button onClick={() => klaar({ beeld: "Terugblik", nummer: geselecteerd.nummer })}>
                  Naar Voorbeeld
                </button>
              </>
            )}
            {!geselecteerd && <p>Na de eerste getoonde zetelstand verschijnt hier de terugblik.</p>}
          </article>
        )}
        {tab === "Geluid" && (
          <article>
            <h3>Tijdsignalen naar de geluidsregie</h3>
            <p>
              {s.avond.geluidsstoring
                ? "Verzenden mislukt. Controleer het OSC-adres."
                : s.avond.geluid.uitgang
                  ? "Actief op " + s.avond.geluid.uitgang
                  : "Uit"}
            </p>
            <button
              className="direct"
              onClick={() => {
                const uit = { ...geluid, uitgang: null };
                stelIn(uit);
                void stuur({ soort: "StelGeluidIn", geluid: uit });
              }}
            >
              Alle signalen uit
            </button>
            <label>
              Actieve uitgang
              <select
                value={geluid.uitgang ?? ""}
                onChange={(e) => stelIn({ ...geluid, uitgang: (e.target.value as Geluid["uitgang"]) || null })}
              >
                <option value="">Uit</option>
                <option>Ether</option>
                <option>Reserve</option>
              </select>
            </label>
            <label>
              OSC-poort op de ingestelde ontvanger
              <input
                type="number"
                min={1024}
                max={65535}
                value={geluid.poort}
                onChange={(e) => stelIn({ ...geluid, poort: Number(e.target.value) })}
              />
            </label>
            <label>
              Vertraging in ms
              <input
                type="number"
                min={0}
                max={500}
                value={geluid.vertraging_ms}
                onChange={(e) => stelIn({ ...geluid, vertraging_ms: Number(e.target.value) })}
              />
            </label>
            {(["stappen", "zetels", "meerderheid", "paneel"] as const).map((k) => (
              <label key={k}>
                <input
                  type="checkbox"
                  checked={geluid[k]}
                  onChange={(e) => stelIn({ ...geluid, [k]: e.target.checked })}
                />
                {k}
              </label>
            ))}
            <button
              disabled={
                geluid.poort < 1024 || geluid.poort > 65535 || geluid.vertraging_ms < 0 || geluid.vertraging_ms > 500
              }
              onClick={() => void stuur({ soort: "StelGeluidIn", geluid }, "Signalen ingesteld")}
            >
              Toepassen
            </button>
          </article>
        )}
        {tab === "Kleurproef" && (
          <article>
            <h3>Herkenbaarheid in SDR</h3>
            {zichten.map((z) => (
              <button key={z} aria-pressed={z === zicht} onClick={() => zetZicht(z)}>
                {z}
              </button>
            ))}
            <p>Simulatie op de invoerkleuren. Controleer het eindbeeld ook op de uitgang.</p>
            {["hoofd", "tekst", "accent"].map(
              (k) =>
                contrast(proef(kleur[k as keyof typeof kleur], zicht), proef(kleur.vlak, zicht)) < 4.5 && (
                  <p key={k}>Laag contrast voor {k} op het stijlvlak.</p>
                ),
            )}
            {proefkleuren.map((p) => {
              const botsing = proefkleuren.filter((q) => p !== q && verwisselbaar(p.staal, q.staal)).map((q) => q.kort);
              return (
                <div key={p.sleutel} className="avond-staal">
                  <i style={{ background: p.staal }} />
                  {p.kort} · {cijfers?.zetels[p.sleutel]}{" "}
                  {botsing.length > 0 && <span>Lijkt op {botsing.join(", ")}</span>}
                </div>
              );
            })}
          </article>
        )}
      </div>
    </section>
  );
}
