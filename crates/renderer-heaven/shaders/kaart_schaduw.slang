// Een zachte schaduw plat op de Kaart: het masker van een gebied in één kleur. Zie kaart/studio.rs.
import unlit;

struct Hoek
{
    float4 op : SV_Position;
    float2 uv : UV;
};

[shader("vertex")]
Hoek vertex(uint i : SV_VertexID)
{
    float4 *a = (float4 *)push.data;
    float2 hoek = ((float2 *)push.vertices)[i];
    float2 plek = hoek * a[1].xy;
    Hoek uit;
    uit.uv = hoek + 0.5;
    uit.op = project(a[0].xyz + float3(plek.x, 0, plek.y));
    return uit;
}

[shader("fragment")]
float4 fragment(Hoek hoek) : SV_Target
{
    float4 kleur = ((float4 *)push.data)[2];
    float dekking = kleur.a * textures[push.pictures.x].Sample(samplers[CLAMP], hoek.uv).r;
    // zonder schaduw ook geen diepte
    if (dekking < 0.001) discard;
    return float4(kleur.rgb * dekking, dekking);
}
