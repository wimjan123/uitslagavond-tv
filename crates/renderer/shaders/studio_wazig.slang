// De studio zoals je hem door matglas ziet, op een kwart van de maat. In twee keer: eerst opzij vanaf het studiobeeld, dan
// omhoog vanaf de uitkomst daarvan.
import studio;

[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position { return backdrop(i); }

// Een klok van 7 pixels bij 1080 beeldlijnen, dus 1,75 pixels hier. Elke greep leest tussen twee pixels in.
static const float PLEK[4] = { 0, 1.4085, 3.2952, 5.2060 };
static const float DEEL[4] = { 0.2280, 0.2938, 0.0838, 0.0084 };

[shader("fragment")]
float4 fragment(float4 at : SV_Position) : SV_Target
{
    Kop *kop = (Kop *)push.data;
    float2 p = at.xy / push.size;
    bool omhoog = kop.soort.x > 0.5;
    float3 som = 0;
    for (int i = -3; i <= 3; i++)
    {
        float ver = PLEK[abs(i)] * sign(i);
        if (omhoog)
        {
            som += textures[push.pictures.x].SampleLevel(samplers[CLAMP], p + float2(0, ver / push.size.y), 0).rgb * DEEL[abs(i)];
            continue;
        }
        // vier pixels van het beeld worden er hier één: lees ze alle vier
        for (int k = 0; k < 4; k++)
        {
            float2 q = p + (float2(ver, 0) + float2((k & 1) == 0 ? -0.25 : 0.25, k < 2 ? -0.25 : 0.25)) / push.size;
            som += studiokleur(kop, push.pictures.x, push.pictures.y, plek_in_beeld(kop, clamp(q, 0.001, 0.999))) * DEEL[abs(i)] * 0.25;
        }
    }
    return float4(som, 1);
}
