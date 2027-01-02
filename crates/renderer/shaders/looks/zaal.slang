// De Zaal staat in meters met de hoogte langs Z. Vloerlicht volgt het tapijt, ook op treden.
import look;

struct Zaal : ILook
{
    Tex albedo;
    Tex relief;
    Tex ruwheid;
    Tex metaal;
    Tex getal;
    Tex voeten;
    Tex wapen;
    float4 albedo_uv; // 1 1 0 0
    float4 relief_uv; // 1 1 0 0
    float4 ruwheid_uv; // 1 1 0 0
    float3 kleur; // 1 1 1
    float3 straling; // 0 0 0
    float glans; // 0.5
    float spotlens; // 0
    float lak; // 0
    float nerfvariatie; // 0
    float vezels; // 0
    float opaal; // 0
    float ruw; // 0.6
    float metaaldeel; // 0
    float diepte; // 1
    float contrast; // 1
    float nabij; // 0
    float bekleding; // 0
    float grijs; // 0
    float dim; // 1
    float4 lijn; // 0 0 0 0
    float3 accent; // 0 0 0
    float3 cijfer; // 0 0 1
    float4 treden; // 0 1 0 0
    float3 opbouw; // 0 0 0
    float3 titel; // 0 0 0

    Surface look(Spot spot)
    {
        Surface s = Surface.of(spot);
        float3 basis = kleur;
        if (nerfvariatie > 0)
        {
            // De kuipen delen één mesh. Kies per draaipunt een vaste uitsnede,
            // identiek voor kleur, ruwheid en reliëf, ook bij een spiegeling.
            float3 plank = frac(spot.origin.xyx * float3(0.1031, 0.1030, 0.0973));
            plank += dot(plank, plank.yzx + 33.33);
            float3 zaag = frac((plank.xxy + plank.yzz) * plank.zyx);
            spot.uv += zaag.xy;
            basis *= 1 + nerfvariatie * (2 * zaag.z - 1);
        }
        if (albedo.given())
        {
            float3 verf = lees(albedo, spot, albedo_uv).rgb;
            basis *= max(0, (verf - 0.5) * contrast + 0.5);
        }
        s.color = lerp(basis, dot(basis, float3(0.2126,0.7152,0.0722)), grijs);
        s.glow = straling * dim;
        // Een bies onder het zitvlak vangt alleen het licht van de Zaal.
        if (bekleding > 0) s.glow *= smoothstep(0.30, 0.36, spot.at.z - spot.origin.z);
        // Een verzonken spot straalt vooral naar beneden. Bij strijklicht is alleen de rand zichtbaar.
        if (spotlens > 0 && spot.near)
            s.glow *= lerp(0.07, 1.0, smoothstep(0.04, 0.51, -spot.view.z));
        s.rough = ruw * (ruwheid.given() ? lees(ruwheid, spot, ruwheid_uv).r : 1);
        s.metal = metaaldeel * (metaal.given() ? lees(metaal, spot, ruwheid_uv).r : 1);
        s.specular = glans;
        s.coat = lak;
        s.fuzz = vezels;
        if (relief.given()) s.normal = spot.bump(lees(relief, spot, relief_uv).xy, diepte);
        // Door de dikkere rand van een buis opaalglas komt minder licht naar de lens.
        if (opaal > 0 && spot.near)
        {
            float front = saturate(dot(spot.view, spot.normal));
            s.glow *= 0.38 + 0.74 * sqrt(front);
            s.coat = 0.32;
        }
        // Partijkleur is een beeldaccent. Het indirecte licht van het leer blijft neutraal.
        if (bekleding > 0 && !spot.near)
        {
            s.color = 0.075;
            s.glow = 0;
        }
        // Zonder tweede UV-laag geeft Heaven hier de UV's van de losse sticker terug.
        if (wapen.given() && spot.near && all(spot.uv1 >= 0) && all(spot.uv1 <= 1))
        {
            float dekking = wapen.sample(spot.uv1, spot.uv1_across, spot.uv1_down).a;
            s.color = lerp(s.color, lerp(float3(0.77,0.71,0.56), s.color * 0.62, nabij), dekking);
            s.glow = lerp(s.glow, lerp(float3(0.1,0.086,0.068), s.glow * 0.62, nabij), dekking);
        }
        if (voeten.given() && spot.near)
        {
            float2 p = spot.at.xy;
            float trap = (length(p) - treden.x) / treden.y;
            float hoogte = clamp(floor(trap) + 1, 0, treden.w) * treden.z;
            // Het profiel beschrijft de looplijn. De plint kan verder liggen dan de trederand.
            // Laat tussen twee opeenvolgende vloerhoogtes ook het hele stootbord licht geven.
            if (abs(spot.at.z - hoogte) <= treden.z + 0.035)
            {
                float2 dx = spot.across.xy, dy = spot.down.xy;
                float2 aslijn = lijn.zw - lijn.xy;
                if (dot(aslijn,aslijn) > 0.00001)
                {
                    float t = saturate(dot(p-lijn.xy,aslijn) / dot(aslijn,aslijn));
                    float d = length(p - lijn.xy - t*aslijn);
                    float ruimte = getal.given() ? smoothstep(0.86, 1.05, length(p-cijfer.xy)/cijfer.z) : 1;
                    // Smalle inleg met afgeschuinde rand. Filter op de afdruk van één pixel.
                    float aa = max(0.006, 0.5 * (length(dx) + length(dy)));
                    float kern = 1 - smoothstep(0.044-aa,0.044+aa,d);
                    float rand = 1 - smoothstep(0.068-aa,0.068+aa,d);
                    s.color *= 1 - 0.46 * rand * ruimte;
                    s.glow += ruimte * accent * (0.77 * kern + 0.15 * rand);
                    if (getal.given())
                    {
                        float2 maat = float2(3.9,-1.95)*cijfer.z;
                        float2 uv = (p-cijfer.xy)/maat + 0.5;
                        if (all(uv > 0) && all(uv < 1)) s.glow += accent * getal.sample(uv,dx/maat,dy/maat).r;
                    }
                }
                if (spot.normal.z > 0.6)
                {
                    if (any(opbouw > 0)) s.color *= 1 + 8 * opbouw * voeten.sample(p/40+0.5,dx/40,dy/40).r;
                    s.glow += float3(1,0.93,0.8)*titel.z*(1-smoothstep(0,4.2,length(p-titel.xy)));
                }
            }
        }
        return s;
    }

    float4 lees(Tex kaart, Spot spot, float4 tr)
    {
        return kaart.sample(spot.uv*tr.xy+tr.zw, spot.uv_across*tr.xy, spot.uv_down*tr.xy);
    }
}
