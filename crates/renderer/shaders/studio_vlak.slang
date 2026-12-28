// Vlakken met een beeld erop, zoals de tekst en de ledschermen. Zonder beeld is een vlak een zachte ronde vlek.
import studio;

struct Gegevens { Kop kop; Rij rijen[1]; }
struct Hoek { float4 at : SV_Position; float3 wereld : WERELD; float2 uv : UV; nointerpolation float4 kleur : KLEUR; }

[shader("vertex")]
Hoek vertex(uint i : SV_VertexID)
{
    Gegevens *g = (Gegevens *)push.data;
    Punt punt = ((Punt *)push.vertices)[i];
    Rij *rij = ((Rij *)&g.rijen[0]) + punt.rij;
    Hoek uit;
    uit.wereld = op_plek(rij, punt.plek);
    uit.at = in_beeld(rij, uit.wereld, &g.kop);
    uit.uv = lerp(rij.uv.xy, rij.uv.zw, punt.licht.xy);
    uit.kleur = rij.kleur;
    return uit;
}

[shader("fragment")]
float4 fragment(Hoek hoek, out uint zicht : SV_Coverage) : SV_Target
{
    Gegevens *g = (Gegevens *)push.data;
    zicht = vrij_zicht(&g.kop, push.pictures.z, hoek.at, hoek.wereld);
    float4 kleur;
    if (push.pictures.x == NONE) kleur = hoek.kleur * smoothstep(0, 1, 1 - length(hoek.uv * 2 - 1));
    else kleur = textures[push.pictures.x].Sample(samplers[CLAMP], hoek.uv) * hoek.kleur;
    if (zicht == 0 || !any(kleur > 0)) discard;
    return kleur;
}
