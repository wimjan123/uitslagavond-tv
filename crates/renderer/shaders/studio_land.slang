// Het land van de Kaart in de studio. De punten en de tabel zijn die van kaart_land.slang; hier komt erbij dat wie ervoor staat
// het afdekt.
import studio;

struct Landpunt { float3 plek; float licht; uint vlak; }
struct Hoek { float4 at : SV_Position; float3 wereld : WERELD; nointerpolation float4 kleur : KLEUR; float licht : LICHT; }

static const uint PROVINCIES = 4;
static const uint KLEUREN = PROVINCIES + 13;

[shader("vertex")]
Hoek vertex(uint i : SV_VertexID)
{
    Kop *kop = (Kop *)push.data;
    float4 *tabel = (float4 *)(push.data + sizeof(Kop));
    Landpunt punt = ((Landpunt *)push.vertices)[i];
    float4 hoogte = tabel[PROVINCIES + ((punt.vlak >> 16) & 0xff)];
    float4 kleur = tabel[KLEUREN + (punt.vlak & 0xffff)];
    if ((punt.vlak >> 24) != 0) kleur.rgb *= float3(0.96, 0.97, 1.10);
    float3 p = float3(punt.plek.x, punt.plek.y * hoogte.x + hoogte.y, punt.plek.z);
    Hoek uit;
    uit.kleur = kleur;
    // plat op de ledwand heeft het land geen reliëf
    uit.licht = kop.soort.z > 0.5 ? 1 : punt.licht;
    uit.wereld = (tabel[0] * p.x + tabel[1] * p.y + tabel[2] * p.z + tabel[3]).xyz;
    uit.at = project(uit.wereld);
    if (kop.soort.y > 0.5) uit.at.z = 0;
    if (kleur.a <= 0 || hoogte.z <= 0) uit.at = float4(2, 2, 2, 1);
    return uit;
}

[shader("fragment")]
float4 fragment(Hoek hoek, out uint zicht : SV_Coverage) : SV_Target
{
    Kop *kop = (Kop *)push.data;
    zicht = vrij_zicht(kop, push.pictures.z, hoek.at, hoek.wereld);
    if (zicht == 0) discard;
    float3 kleur = hoek.kleur.rgb * hoek.licht;
    // De Zetellijn heeft een matte afwerking, ook bij een andere studiocamera.
    float dekking = kop.soort.z < 0 ? -kop.soort.z : 1;
    return float4(kleur, 1) * (hoek.kleur.a * dekking);
}
