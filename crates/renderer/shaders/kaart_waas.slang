// De Kaart onscherp, achter een Sjabloon op Zaal donker. Een kleinere kopie van het doek, vloeiend vergroot, is een
// zacht gemiddelde zonder patroon. Zie `Kaartuitvoer::zet_in` in kaart/mod.rs.
import stroke;

// Hoe breed, in pixels, een punt wordt, en hoe dekkend het beeld is.
struct Waas { float breed, dekking; }

// Een kopie met een derdegraads kromme ertussen: zestien pixels in vier keer kijken.
float3 vloeiend(Texture2D<float4> doek, float2 uv, float laag)
{
    uint breed, hoog, lagen;
    doek.GetDimensions(uint(laag), breed, hoog, lagen);
    float2 maat = float2(breed, hoog), p = uv * maat - 0.5, f = frac(p);
    p -= f;
    float2 g = 1 - f, f2 = f * f, f3 = f2 * f;
    float2 w0 = g * g * g / 6, w1 = (4 - 6 * f2 + 3 * f3) / 6, w3 = f3 / 6, w2 = 1 - w0 - w1 - w3;
    float2 links = w0 + w1, rechts = w2 + w3;
    float2 a = (p - 0.5 + w1 / links) / maat, b = (p + 1.5 + w3 / rechts) / maat;
    SamplerState s = samplers[CLAMP];
    return links.y * (links.x * doek.SampleLevel(s, a, laag).rgb + rechts.x * doek.SampleLevel(s, float2(b.x, a.y), laag).rgb)
        + rechts.y * (links.x * doek.SampleLevel(s, float2(a.x, b.y), laag).rgb + rechts.x * doek.SampleLevel(s, b, laag).rgb);
}

[shader("vertex")]
Corner vertex(uint corner : SV_VertexID, uint mark : SV_InstanceID) { return corner_of(corner, mark); }

[shader("fragment")]
float4 fragment(Corner corner) : SV_Target
{
    Waas *waas = (Waas *)push.data;
    Texture2D<float4> doek = textures[push.pictures.x];
    float2 uv = place_of(corner);
    // Een kwart van de breedte is de spreiding, zoals bij een lens. Een pixel van een kopie spreidt 0,645 van zijn maat.
    float pixel = waas.breed / 4 / 0.645;
    float3 kleur;
    if (pixel < 1) kleur = lerp(doek.SampleLevel(samplers[CLAMP], uv, 0).rgb, vloeiend(doek, uv, 0), pixel);
    else
    {
        float laag = log2(pixel);
        kleur = lerp(vloeiend(doek, uv, floor(laag)), vloeiend(doek, uv, floor(laag) + 1), frac(laag));
    }
    return over_light(kleur, share_of(corner) * waas.dekking);
}
