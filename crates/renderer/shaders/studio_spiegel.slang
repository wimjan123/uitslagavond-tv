// Het paneel in het glanzende blad van de tafel: het spiegelbeeld is apart getekend. Verder van de voet is het waziger en zwakker.
import studio;

struct Gegevens { Kop kop; Rij rij; }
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
    static const float2 RONDOM[8] = {
        float2(0.36, 0.1), float2(-0.3, 0.36), float2(-0.12, -0.42), float2(0.62, -0.42),
        float2(0.24, 0.78), float2(-0.78, -0.1), float2(0.05, -0.92), float2(-0.62, 0.74),
    };
    Gegevens *g = (Gegevens *)push.data;
    zicht = vrij_zicht(&g.kop, push.pictures.z, hoek.at, hoek.wereld);
    if (zicht == 0) discard;
    float2 p = hoek.at.xy / push.size;
    float ver = hoek.uv.y, straal = 0.003 + 0.030 * ver;
    // het spiegelbeeld heeft kleinere kopieën: acht grepen uit de juiste zijn genoeg
    float trap = log2(max(straal * push.size.y * 0.5 * 0.5, 1));
    float4 som = 0;
    for (uint i = 0; i < 8; i++) som += textures[push.pictures.x].SampleLevel(samplers[CLAMP], p + RONDOM[i] * straal, trap) / 8;
    float opzij = smoothstep(0, 0.10, hoek.uv.x) * smoothstep(0, 0.10, 1 - hoek.uv.x);
    float sterk = 0.30 * pow(1 - ver, 1.3) * opzij * g.rij.kleur.a;
    return float4(som.rgb, som.a * 0.55) * sterk;
}
