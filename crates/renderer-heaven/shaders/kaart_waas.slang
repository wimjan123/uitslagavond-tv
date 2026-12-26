// De Kaart onscherp, achter een Sjabloon op Zaal donker: een rond gemiddelde uit een kleinere kopie van het doek. Zie
// `Kaartuitvoer::zet_in` in kaart/mod.rs.
import stroke;

// Hoe breed, in pixels, een punt wordt, en hoe dekkend het beeld is.
struct Waas { float breed, dekking; }

[shader("vertex")]
Corner vertex(uint corner : SV_VertexID, uint mark : SV_InstanceID) { return corner_of(corner, mark); }

[shader("fragment")]
float4 fragment(Corner corner) : SV_Target
{
    Waas *waas = (Waas *)push.data;
    // een kwart van de breedte is de spreiding, zoals bij een lens
    float spreiding = waas.breed / 4;
    float stap = spreiding * 0.75;
    float laag = max(log2(max(stap, 1)), 0);
    float2 uv = place_of(corner), pixel = 1 / push.size;
    float4 som = 0;
    float gewicht = 0;
    for (int y = -3; y <= 3; y++)
        for (int x = -3; x <= 3; x++)
        {
            float ver = square(stap / max(spreiding, 1e-3)) * (x * x + y * y);
            if (x * x + y * y > 10) continue;
            float g = exp(-0.5 * ver);
            som += g * textures[push.pictures.x].SampleLevel(samplers[CLAMP], uv + float2(x, y) * stap * pixel, laag);
            gewicht += g;
        }
    return over_light(som.rgb / gewicht, share_of(corner) * waas.dekking);
}
