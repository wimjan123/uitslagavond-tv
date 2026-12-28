// Blokken, streepjes en het land: een vaste kleur per rij, met het licht dat in de vorm zit.
import studio;

struct Gegevens { Kop kop; Rij rijen[1]; }
struct Hoek { float4 at : SV_Position; float3 wereld : WERELD; float4 kleur : KLEUR; }

[shader("vertex")]
Hoek vertex(uint i : SV_VertexID)
{
    Gegevens *g = (Gegevens *)push.data;
    Punt punt = ((Punt *)push.vertices)[i];
    Rij *rij = ((Rij *)&g.rijen[0]) + punt.rij;
    Hoek uit;
    uit.wereld = op_plek(rij, punt.plek);
    uit.at = in_beeld(rij, uit.wereld, &g.kop);
    uit.kleur = float4(rij.kleur.rgb * punt.licht.rgb, 1) * max(rij.kleur.a, 0);
    return uit;
}

[shader("fragment")]
float4 fragment(Hoek hoek, out uint zicht : SV_Coverage) : SV_Target
{
    Gegevens *g = (Gegevens *)push.data;
    zicht = vrij_zicht(&g.kop, push.pictures.z, hoek.at, hoek.wereld);
    if (zicht == 0) discard;
    return hoek.kleur;
}
