// De achtergrond van de Kaart, in beeldruimte: de zee met twee zachte gloeden en daarin traag bewegende glasscherven.
// Gemengd in de getallen van het scherm, zoals een vormgever het in een tekenprogramma ziet. Zie kaart/studio.rs.
import unlit;

static const uint AANTAL = 13;
// Per scherf: halve maat (x, y), waas, en dekking (negatief: alleen omlijning).
static const float4 MATEN[AANTAL] = {
    float4(95, 65, 14.4, 0.34),
    float4(60, 115, 11.2, -0.16),
    float4(30, 210, 16.0, 0.13),
    float4(25, 150, 17.6, 0.12),
    float4(45, 110, 25.6, 0.20),
    float4(130, 9, 4.8, 0.20),
    float4(45, 6, 3.2, 0.30),
    float4(9, 115, 6.4, 0.16),
    float4(165, 95, 4.8, -0.10),
    float4(120, 75, 8.0, -0.07),
    float4(130, 85, 22.4, 0.12),
    float4(90, 55, 19.2, 0.10),
    float4(75, 47, 16.0, 0.10),
};

struct Achtergrond
{
    float4 zee, gloed, licht;
    float4 oog, opzij, omhoog, vooruit;
    float4 scherven[AANTAL];
}

float gloed(float2 p, float2 midden, float2 straal) { return smoothstep(0, 1, 1 - length((p - midden) / straal)); }

float3 licht_van(float3 scherm) { return select(scherm <= 0.04045, scherm / 12.92, pow((scherm + 0.055) / 1.055, 2.4)); }

[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position { return backdrop(i); }

[shader("fragment")]
float4 fragment(float4 op : SV_Position) : SV_Target
{
    Achtergrond *a = (Achtergrond *)push.data;
    float2 uv = op.xy / push.size;
    float2 p = uv * float2(1920, 1080);
    float licht = gloed(p, a.licht.xy, float2(1000, 800)) + 0.85 * gloed(p, a.licht.zw, float2(900, 700));
    float3 kleur = lerp(a.zee.rgb, a.gloed.rgb, min(licht, 1));
    float sterk = a.gloed.w;
    if (sterk > 0)
    {
        float3 glas = lerp(a.gloed.rgb, 1, 0.72);
        for (uint i = 0; i < AANTAL; i++)
        {
            float4 s = a.scherven[i], m = MATEN[i];
            float2 q = p - s.xy;
            float2 d = abs(float2(dot(q, s.zw), q.y * s.z - q.x * s.w)) - m.xy;
            float buiten = max(d.x, d.y);
            float vlak = m.w < 0 ? 1 - smoothstep(1.5, 1.5 + m.z, abs(buiten)) : 1 - smoothstep(-m.z, m.z, buiten);
            kleur = lerp(kleur, glas, vlak * abs(m.w) * sterk);
        }
    }
    // ver weg loopt de vloer over in de zee
    float3 straal = a.vooruit.xyz + a.opzij.xyz * (uv.x * 2 - 1) + a.omhoog.xyz * (1 - uv.y * 2);
    float2 grond = a.oog.xz - straal.xz * (a.oog.y / min(straal.y, -1e-4));
    return float4(licht_van(lerp(kleur, a.zee.rgb, smoothstep(1400, 2800, length(grond)))), 1);
}
