// Matglas: de studio erachter is zacht te zien, met de kleur van het glas erover en een lichte glans die meeschuift met de camera.
import studio;

struct Gegevens
{
    Kop kop;
    Rij rij;
    // De kleur van het glas met zijn dichtheid.
    float4 tint;
    // x: in de spiegeling kijkt de camera de andere kant op, omhoog of omlaag.
    float4 kant;
}
struct Hoek { float4 at : SV_Position; float3 wereld : WERELD; float2 uv : UV; }

[shader("vertex")]
Hoek vertex(uint i : SV_VertexID)
{
    Gegevens *g = (Gegevens *)push.data;
    Punt punt = ((Punt *)push.vertices)[i];
    Hoek uit;
    uit.wereld = op_plek(&g.rij, punt.plek);
    uit.at = in_beeld(&g.rij, uit.wereld, &g.kop);
    uit.uv = punt.licht.xy;
    return uit;
}

[shader("fragment")]
float4 fragment(Hoek hoek, out uint zicht : SV_Coverage) : SV_Target
{
    Gegevens *g = (Gegevens *)push.data;
    zicht = vrij_zicht(&g.kop, push.pictures.z, hoek.at, hoek.wereld);
    if (zicht == 0) discard;
    float2 p = hoek.at.xy / push.size, uv = hoek.uv;
    if (g.kant.x > 0.5) p.y = 1 - p.y;
    float3 c = lerp(textures[push.pictures.x].SampleLevel(samplers[CLAMP], p, 0).rgb, g.tint.rgb, g.tint.a);
    float3 naar = normalize(g.kop.oog.xyz - hoek.wereld);
    // twee schuine banen licht, zoals een lamp in de ruit
    float f = frac((uv.x * 0.85 + uv.y + naar.x * 1.4) * 0.62);
    float baan = smoothstep(0, 0.07, f - 0.40) * smoothstep(0, 0.07, 0.56 - f) + 0.6 * smoothstep(0, 0.03, f - 0.60) * smoothstep(0, 0.03, 0.65 - f);
    c += float3(0.55, 0.68, 1.0) * baan * 0.028;
    // naar de rand vangt het glas meer licht
    float rand = min(min(uv.x, 1 - uv.x), min(uv.y, 1 - uv.y));
    c += float3(0.50, 0.62, 1.0) * 0.06 * exp(-rand * 34);
    c += float3(0.40, 0.52, 1.0) * 0.018 * (1 - uv.y);
    return float4(c, 1) * saturate(g.rij.kleur.a);
}
