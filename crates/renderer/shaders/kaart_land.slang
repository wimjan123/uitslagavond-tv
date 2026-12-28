// Het hele land in één keer: elk punt hoort bij een vlak, en de kleur van dat vlak staat in een tabel. Zie kaart/land.rs.
import unlit;

struct Punt
{
    float3 plek;
    float licht;
    // het vlak, de Provincie (vanaf bit 16) en of het een zijwand is (bit 24)
    uint vlak;
}

struct Hoek
{
    float4 op : SV_Position;
    nointerpolation float4 kleur : KLEUR;
    float licht : LICHT;
}

static const uint PROVINCIES = 4;
static const uint KLEUREN = PROVINCIES + 13;

[shader("vertex")]
Hoek vertex(uint i : SV_VertexID)
{
    Punt punt = ((Punt *)push.vertices)[i];
    float4 *tabel = (float4 *)push.data;
    float4 hoogte = tabel[PROVINCIES + ((punt.vlak >> 16) & 0xff)];
    float4 kleur = tabel[KLEUREN + (punt.vlak & 0xffff)];
    // een zijwand vangt iets meer blauw
    if ((punt.vlak >> 24) != 0) kleur.rgb *= float3(0.96, 0.97, 1.10);
    Hoek hoek;
    hoek.kleur = kleur;
    hoek.licht = punt.licht;
    // wat onzichtbaar is valt buiten beeld, zodat het ook geen diepte schrijft
    if (kleur.a <= 0 || hoogte.z <= 0)
    {
        hoek.op = float4(0, 0, -1, 1);
        return hoek;
    }
    float3 p = float3(punt.plek.x, punt.plek.y * hoogte.x + hoogte.y, punt.plek.z);
    hoek.op = project((tabel[0] * p.x + tabel[1] * p.y + tabel[2] * p.z + tabel[3]).xyz);
    return hoek;
}

[shader("fragment")]
float4 fragment(Hoek hoek) : SV_Target
{
    return float4(hoek.kleur.rgb * hoek.licht * hoek.kleur.a, hoek.kleur.a);
}
