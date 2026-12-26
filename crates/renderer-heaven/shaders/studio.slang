// Wat alle vlakken in de virtuele studio delen: de camera van het studiobeeld, wat ervoor staat, en de scherven bij de sprong
// naar de Kaart. De gegevens komen uit src/ar/scene.rs, byte voor byte.
__exported import unlit;

// Vooraan in de gegevens van elke tekening.
struct Kop
{
    // Waar de camera staat, en op welke afstand de scherven staan, in meter.
    float4 oog;
    // De assen van de camera van het studiobeeld, met achter `rechts` en `op` de halve maat op 1 meter en achter `vooruit` de
    // meters per stap van de dieptekaart.
    float4 rechts;
    float4 op;
    float4 vooruit;
    // Dezelfde assen van de camera die nu tekent, al zo lang als de halve maat op 1 meter.
    float4 kijk_rechts;
    float4 kijk_op;
    // Achter `kijk` staat of het beeld video is: die vult het beeld precies en heeft geen diepte.
    float4 kijk;
    // De kleur van de achtergrond van de Kaart, en hoe ver de scherven dicht zijn.
    float4 sprong;
    // x: wat voor het vlak staat, dekt het af. y: het vlak ligt plat op de tafel of de vloer, onder al het andere.
    float4 soort;
}

struct Punt { float3 plek; uint rij; float4 licht; }
struct Rij { float4 x, y, z, kleur, uv; }

float3 op_plek(Rij *rij, float3 p)
{
    float4 q = float4(p, 1);
    return float3(dot(rij.x, q), dot(rij.y, q), dot(rij.z, q));
}

// Een rij die niets tekent, komt buiten beeld.
float4 in_beeld(Rij *rij, float3 wereld, Kop *kop)
{
    if (rij.kleur.a < 0) return float4(2, 2, 2, 1);
    float4 at = project(wereld);
    return kop.soort.y > 0.5 ? float4(at.xy, 0, at.w) : at;
}

float3 naar_licht(float3 c) { return select(c <= 0.04045, c / 12.92, pow((c + 0.055) / 1.055, 2.4)); }

// De richting waarin een punt van het beeld kijkt.
float3 straal(Kop *kop, float2 p)
{
    return kop.kijk.xyz + kop.kijk_rechts.xyz * (p.x * 2 - 1) + kop.kijk_op.xyz * (1 - p.y * 2);
}

// Waar een richting in het studiobeeld staat.
float2 in_studiobeeld(Kop *kop, float3 naar)
{
    float langs = dot(naar, kop.vooruit.xyz);
    return float2(0.5 + 0.5 * dot(naar, kop.rechts.xyz) / (langs * kop.rechts.w), 0.5 - 0.5 * dot(naar, kop.op.xyz) / (langs * kop.op.w));
}

float2 plek_in_beeld(Kop *kop, float2 p) { return kop.kijk.w > 0.5 ? p : in_studiobeeld(kop, straal(kop, p)); }

// Het studiobeeld (`beeld`), of een videobeeld met zijn helderheid in `beeld` en zijn kleur in `kleur`: BT.709, 16 tot 235.
float3 studiokleur(Kop *kop, uint beeld, uint kleur, float2 uv)
{
    float4 a = textures[beeld].SampleLevel(samplers[CLAMP], uv, 0);
    if (kop.kijk.w < 0.5) return a.rgb;
    float y = (a.r * 255 - 16) / 219;
    float2 c = (textures[kleur].SampleLevel(samplers[CLAMP], uv, 0).rg * 255 - 128) / 224;
    return naar_licht(saturate(float3(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x)));
}

// Schuine scherven schuiven om en om van boven en van onder dicht. Geeft hoeveel van dit punt al bij de Kaart hoort, en het
// licht op hun rand.
float2 scherven(Kop *kop, float2 p)
{
    static const float KANTEN[8] = { -900, 60, 330, 720, 960, 1330, 1690, 2900 };
    static const float BEURT[7] = { 3, 1, 0, 2, 4, 5, 6 };
    // schuin over 0,418879 radialen
    static const float COS = 0.91354547, SIN = 0.40673662;
    float2 q = p * float2(1920, 1080) - float2(0, 540);
    float u = q.x * COS + q.y * SIN, v = q.y * COS - q.x * SIN;
    float dicht = 0, licht = 0;
    for (uint i = 0; i < 7; i++)
    {
        float t = saturate((kop.sprong.w - BEURT[i] / 6 * 0.4) / 0.6);
        if (t <= 0) continue;
        float ver = 1 - pow(1 - t, 3);
        float grens = -1500 + 3000 * ver;
        float opzij = min(u - KANTEN[i], KANTEN[i + 1] - u) + (t >= 0.999 ? 3 : 0);
        float d = min(opzij, (i & 1) == 1 ? grens - v : v + grens);
        dicht = max(dicht, saturate(d / 1.6 + 0.5));
        licht = max(licht, exp(-(d * d) / 4.84) * sqrt(1 - ver));
    }
    return float2(dicht, licht);
}

// Welke van de vier samples van een pixel vrij zicht hebben op `wereld`: ligt daar in het studiobeeld iets dichterbij, dan dekt
// dat dit punt af. Zo is de rand glad terwijl de shader maar één keer per pixel rekent.
uint vrij_zicht(Kop *kop, uint diepte, float4 at, float3 wereld)
{
    static const float2 SAMPLES[4] = { float2(-0.125, -0.375), float2(0.375, -0.125), float2(-0.375, 0.125), float2(0.125, 0.375) };
    float3 dx = ddx(wereld), dy = ddy(wereld);
    if (kop.soort.x < 0.5) return 15;
    float3 naar = wereld - kop.oog.xyz;
    // op een scherf staat alleen nog de Kaart, op een vaste afstand
    if (kop.sprong.w > 0 && scherven(kop, at.xy / push.size).x > 0.5) return dot(naar, kop.kijk.xyz) <= kop.oog.w ? 15 : 0;
    if (diepte == NONE) return 15;
    uint2 maat;
    numbers[diepte].GetDimensions(maat.x, maat.y);
    uint vrij = 0;
    for (uint i = 0; i < 4; i++)
    {
        float3 p = naar + dx * SAMPLES[i].x + dy * SAMPLES[i].y;
        float2 uv = clamp(in_studiobeeld(kop, p) * maat, 0, maat - 1.0);
        uint stap = numbers[diepte].Load(int3(int2(uv), 0)).r;
        // zonder diepte is er alleen achtergrond, oneindig ver weg
        if (stap == 0 || dot(p, kop.vooruit.xyz) <= stap * kop.vooruit.w) vrij |= 1u << i;
    }
    return vrij;
}
