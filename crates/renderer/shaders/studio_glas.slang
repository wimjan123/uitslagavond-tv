// Matglas: de studio erachter is zacht te zien, met de kleur van het glas erover en een zwakke weerspiegeling van het studiobeeld.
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
    float3 naar = normalize(g.kop.oog.xyz - hoek.wereld);
    float3 achtergrond = textures[push.pictures.x].SampleLevel(samplers[CLAMP], p, 0).rgb;
    // Alleen bij een gekalibreerd studiobeeld. De tekst staat apart vóór het glas.
    if (push.pictures.z != NONE && g.kant.x < 0.5 && g.kop.soort.w < 0.5)
    {
        float2 offset = (uv - 0.5) * 0.008;
        achtergrond = textures[push.pictures.x].SampleLevel(samplers[CLAMP], saturate(p+offset), 0).rgb;
        float2 terug = float2(1-p.x, p.y) + 0.055 * naar.xy;
        float3 omgeving = textures[push.pictures.x].SampleLevel(samplers[CLAMP], saturate(terug), 0).rgb;
        achtergrond = lerp(achtergrond, omgeving, 0.065);
    }
    float3 c = lerp(achtergrond, g.tint.rgb, g.tint.a);
    // naar de rand vangt het glas meer licht
    float rand = min(min(uv.x, 1 - uv.x), min(uv.y, 1 - uv.y));
    c += float3(0.50, 0.62, 1.0) * 0.06 * exp(-rand * 34);
    c += float3(0.40, 0.52, 1.0) * 0.018 * (1 - uv.y);
    return float4(c, 1) * saturate(g.rij.kleur.a);
}
