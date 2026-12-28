// Het beeld van de studio, vanaf de camera die nu tekent.
import studio;

[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position { return backdrop(i); }

[shader("fragment")]
float4 fragment(float4 at : SV_Position) : SV_Target
{
    Kop *kop = (Kop *)push.data;
    float2 p = at.xy / push.size;
    float3 kleur = studiokleur(kop, push.pictures.x, push.pictures.y, plek_in_beeld(kop, p));
    if (kop.sprong.w <= 0) return float4(kleur, 1);
    // waar een scherf ligt, is dit beeld doorzichtig en zie je de Kaart eronder
    float2 scherf = scherven(kop, p);
    float rand = scherf.y * 0.55;
    float dekking = max(1 - scherf.x, rand);
    return float4(lerp(lerp(kleur, kop.sprong.rgb, scherf.x), float3(0.75, 0.88, 1.0), rand) * dekking, dekking);
}
