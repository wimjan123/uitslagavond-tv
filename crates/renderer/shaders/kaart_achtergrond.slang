// De achtergrond van de Kaart, in beeldruimte: de zee met twee zachte gloeden.
// Gemengd in de getallen van het scherm, zoals een vormgever het in een tekenprogramma ziet. Zie kaart/studio.rs.
import unlit;

struct Achtergrond
{
    float4 zee, gloed, licht;
    float4 oog, opzij, omhoog, vooruit;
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
    // ver weg loopt de vloer over in de zee
    float3 straal = a.vooruit.xyz + a.opzij.xyz * (uv.x * 2 - 1) + a.omhoog.xyz * (1 - uv.y * 2);
    float2 grond = a.oog.xz - straal.xz * (a.oog.y / min(straal.y, -1e-4));
    return float4(licht_van(lerp(kleur, a.zee.rgb, smoothstep(1400, 2800, length(grond)))), 1);
}
