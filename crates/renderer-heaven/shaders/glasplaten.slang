// Glasplaten die in de diepte tuimelen. src/layout2d/glasplaten.rs rekent per beeld uit hoe elke plaat staat; hier snijdt
// de kijkstraal van een pixel de voorkant en de achterkant van de plaat. De afstand tot de rand geeft de rand, de vulling
// en de onscherpte.
import stroke;

// Byte voor byte de structs `Plaat` en `Glas` uit src/layout2d/glasplaten.rs.
struct Plaat
{
    float4 u_as;
    float4 v_as;
    float4 normaal;
    float4 maat_waas_glans;
}

struct Glas
{
    float4 kleur;
    float4 maat;
    float4 stand;
    Plaat platen[15];
}

static const uint AANTAL = 15;
static const float BRANDPUNT = 1500;
// Hoe verder weg, hoe zwakker: lerp(1, 0.35, z / 1100) voor elke plaat, van z = 260 tot en met 1050.
static const float DIEP[AANTAL] = {
    0.84636, 0.94682, 0.75182, 0.92909, 0.69273, 0.53909, 0.79909, 0.88182,
    0.62182, 0.91136, 0.82273, 0.72818, 0.64545, 0.46818, 0.37955,
};

// Hoe dekkend de rand is op `d` pixels ervandaan. Een onscherpe rand is breder en zwakker.
float lijn(float d, float waas) { return (1 - smoothstep(1, 1 + waas, abs(d))) * min(1, 4 / (1 + waas)); }

[shader("vertex")]
Corner vertex(uint corner : SV_VertexID, uint mark : SV_InstanceID) { return corner_of(corner, mark); }

[shader("fragment")]
float4 fragment(Corner corner) : SV_Target
{
    Glas *g = (Glas *)push.data;
    float2 uv = place_of(corner);
    float rechts = g.stand.w > 0 ? 1 - smoothstep(1 - g.stand.w, 1, uv.x) : 1;
    float zichtbaar = g.stand.x * rechts * share_of(corner);
    if (zichtbaar <= 0) return 0;

    float3 straal = float3((uv - 0.5) * g.maat.zw, BRANDPUNT);
    float per_lengte = 1 / length(straal);
    float3 som = 0;
    float dekking = 0;
    for (uint i = 0; i < AANTAL; i++)
    {
        Plaat *p = &g.platen[i];
        float noemer = dot(straal, p.normaal.xyz);
        // De plaat staat op zijn kant.
        if (abs(noemer) < 24) continue;
        float schuin = clamp(abs(noemer) * per_lengte, 0.12, 1);
        float2 maat = p.maat_waas_glans.xy;
        float2 loop = float2(dot(straal, p.u_as.xyz), dot(straal, p.v_as.xyz));
        float vulling = 0, rand = 0;
        for (int kant = -1; kant <= 1; kant += 2)
        {
            float t = (p.normaal.w + kant * g.maat.x) / noemer;
            if (t <= 0.05) continue;
            float2 q = float2(p.u_as.w, p.v_as.w) + t * loop;
            float2 buiten = abs(q) - maat;
            float d = max(buiten.x, buiten.y);
            float waas = p.maat_waas_glans.z / schuin * t;
            if (d >= 1 + waas) continue;
            float verloop = 0.35 + 0.65 * saturate(0.5 + q.y * 0.5 * sign(noemer) / maat.y);
            vulling = max(vulling, (1 - smoothstep(-waas, waas, d)) * (0.05 + p.maat_waas_glans.w * verloop));
            rand = max(rand, lijn(d, waas) * (0.30 + 0.45 * verloop));
        }
        float a = saturate(vulling + rand) * DIEP[i];
        som = lerp(som, lerp(g.kleur.rgb, float3(1), clamp(vulling * 0.7 + rand * 0.25, 0, 0.8)), a);
        dekking += a * (1 - dekking);
    }
    return over_light(som / max(dekking, 0.0001), dekking * zichtbaar);
}
