#ifndef SRISHTI_GROUND_INCLUDED
#define SRISHTI_GROUND_INCLUDED

TEXTURE2D_ARRAY(_GroundColour);
TEXTURE2D_ARRAY(_GroundSurface);
SAMPLER(sampler_GroundColour);
TEXTURE2D(_CoverA);
TEXTURE2D(_CoverB);
SAMPLER(sampler_CoverA);
float4 _CoverA_TexelSize;
half _Macro;

// In the order of GroundLayer: grass, forest floor, cliff, scree, clay, wet sand, water bed, snow.
#define LAYERS 8
#define CLIFF 2
static const float TileMetres[LAYERS] = { 4, 5.5, 17, 6, 4, 15, 4, 7 };
static const half Smoothness[LAYERS] = { 0.12, 0.1, 0.14, 0.1, 0.12, 0.26, 0.4, 0.3 };
static const half Bumpiness[LAYERS] = { 0.8, 0.9, 1.2, 1, 0.8, 0.8, 1, 0.6 };
// Corrects each scan to what it should look like in this world, such as greener grass and white snow.
static const half3 Tint[LAYERS] =
{
    half3(0.46, 0.66, 0.4), half3(0.46, 0.6, 0.5), half3(0.82, 0.98, 1.2), half3(1.5, 1.45, 1.35),
    half3(1.5, 1.6, 1.6), half3(0.95, 0.92, 0.85), half3(0.7, 0.7, 0.7), half3(2.6, 2.65, 2.75)
};
// How many times larger the texture is drawn far away, where the small one would blur to one colour.
#define FAR_SCALE 7.3
#define FAR_FROM 25.0
#define FAR_FULL 150.0

float Hash(float2 p)
{
    float3 q = frac(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

float ValueNoise(float2 p)
{
    float2 i = floor(p), f = p - i;
    f = f * f * (3 - 2 * f);
    return lerp(lerp(Hash(i), Hash(i + float2(1, 0)), f.x), lerp(Hash(i + float2(0, 1)), Hash(i + 1), f.x), f.y);
}

struct Ground
{
    half3 colour;
    half2 bump;
    half height;
};

Ground SampleAt(float2 uv, float2 dx, float2 dy, uint layer)
{
    half3 surface = SAMPLE_TEXTURE2D_ARRAY_GRAD(_GroundSurface, sampler_GroundColour, uv, layer, dx, dy).rgb;
    Ground g;
    g.colour = SAMPLE_TEXTURE2D_ARRAY_GRAD(_GroundColour, sampler_GroundColour, uv, layer, dx, dy).rgb;
    g.bump = surface.rg * 2 - 1;
    g.height = surface.b;
    return g;
}

Ground Mix(Ground a, Ground b, half t)
{
    a.colour = lerp(a.colour, b.colour, t);
    a.bump = lerp(a.bump, b.bump, t);
    a.height = lerp(a.height, b.height, t);
    return a;
}

// Patches about as wide as the texture each take the texture from another place, so it never lines up with itself.
Ground SampleVaried(float2 uv, float2 dx, float2 dy, uint layer)
{
    float k = ValueNoise(uv * 0.71 + layer * 19.7) * 8;
    float i = floor(k);
    half t = smoothstep(0.3, 0.7, k - i);
    float2 offsetA = sin(float2(3, 7) * i) * 5.3;
    float2 offsetB = sin(float2(3, 7) * (i + 1)) * 5.3;
    Ground g;
    [branch] if (t <= 0) g = SampleAt(uv + offsetA, dx, dy, layer);
    else [branch] if (t >= 1) g = SampleAt(uv + offsetB, dx, dy, layer);
    else g = Mix(SampleAt(uv + offsetA, dx, dy, layer), SampleAt(uv + offsetB, dx, dy, layer), t);
    return g;
}

Ground SampleScaled(float2 uv, float2 dx, float2 dy, uint layer, half farShare)
{
    Ground g;
    [branch] if (farShare <= 0) g = SampleVaried(uv, dx, dy, layer);
    else [branch] if (farShare >= 1) g = SampleVaried(uv / FAR_SCALE, dx / FAR_SCALE, dy / FAR_SCALE, layer);
    else g = Mix(SampleVaried(uv, dx, dy, layer), SampleVaried(uv / FAR_SCALE, dx / FAR_SCALE, dy / FAR_SCALE, layer), farShare);
    return g;
}

void GroundFragment(Varyings IN, out half4 outColor : SV_Target0)
{
    float3 p = IN.positionWS;
    half3 up = normalize(IN.normal.xyz);
    float2 coverUV = (IN.uvMainAndLM.xy * (_CoverA_TexelSize.zw - 1) + 0.5) * _CoverA_TexelSize.xy;
    half4 coverA = SAMPLE_TEXTURE2D(_CoverA, sampler_CoverA, coverUV);
    half4 coverB = SAMPLE_TEXTURE2D(_CoverB, sampler_CoverA, coverUV);
    half cover[LAYERS] = { coverA.r, coverA.g, coverA.b, coverA.a, coverB.r, coverB.g, coverB.b, coverB.a };

    float3 px = ddx(p), py = ddy(p);
    half farShare = smoothstep(FAR_FROM, FAR_FULL, distance(p, _WorldSpaceCameraPos));
    // Cliffs are seen from the side.
    half2 side = abs(up.xz);
    side = pow(side, 4);
    side /= max(side.x + side.y, 1e-4);

    half3 colours[LAYERS];
    half3 normals[LAYERS];
    half strength[LAYERS];
    half highest = 0;
    uint i;
    [unroll] for (i = 0; i < LAYERS; i++)
    {
        colours[i] = 0;
        normals[i] = up;
        strength[i] = 0;
        [branch] if (cover[i] > 0.01)
        {
            float scale = 1 / TileMetres[i];
            Ground g;
            if (i == CLIFF)
            {
                Ground x = (Ground)0, z = (Ground)0;
                [branch] if (side.x > 0.03) x = SampleScaled(p.zy * scale, px.zy * scale, py.zy * scale, i, farShare);
                [branch] if (side.y > 0.03) z = SampleScaled(p.xy * scale, px.xy * scale, py.xy * scale, i, farShare);
                half share = side.y <= 0.03 ? 0 : side.x <= 0.03 ? 1 : side.y;
                g = Mix(x, z, share);
                normals[i] = up + half3(0, x.bump.y, x.bump.x) * ((1 - share) * Bumpiness[i]) + half3(z.bump.x, z.bump.y, 0) * (share * Bumpiness[i]);
            }
            else
            {
                g = SampleScaled(p.xz * scale, px.xz * scale, py.xz * scale, i, farShare);
                normals[i] = up + half3(g.bump.x, 0, g.bump.y) * Bumpiness[i];
            }
            colours[i] = g.colour * Tint[i];
            // Stones stick out of the sand that covers them, rather than fading into it.
            strength[i] = cover[i] * (0.35 + g.height);
            highest = max(highest, strength[i]);
        }
    }

    half3 albedo = 0, normal = 0;
    half smoothness = 0, total = 0;
    half depth = 0.22 * highest + 0.01;
    [unroll] for (i = 0; i < LAYERS; i++)
    {
        half w = max(strength[i] - highest + depth, 0) * step(0.01, cover[i]);
        albedo += colours[i] * w;
        normal += normals[i] * w;
        smoothness += Smoothness[i] * w;
        total += w;
    }
    albedo /= total;
    smoothness /= total;

    // Meadows and slopes are never one even colour.
    half broad = ValueNoise(p.xz / 190) * 0.6 + ValueNoise(p.xz / 61 + 7) * 0.4 - 0.5;
    half fine = ValueNoise(p.xz / 17 + 3) - 0.5;
    albedo *= 1 + _Macro * (broad * 0.7 + fine * 0.25);
    half plants = cover[0] + cover[1] * 0.5;
    albedo *= lerp(half3(1, 1, 1), half3(1.3, 1.08, 0.8), saturate(broad * 2.4 + fine * 0.5) * plants * _Macro * 2);

    InputData inputData;
    InitializeInputData(IN, half3(0, 0, 1), inputData);
    inputData.normalWS = normalize(normal);
    InitializeBakedGIData(IN, inputData);
    URP_LIGHT_ACCUM4 color = UniversalFragmentPBR(inputData, albedo, 0, half3(0, 0, 0), smoothness, 1, half3(0, 0, 0), 1);
    SplatmapFinalColor(color, IN.clipPos);
    outColor = half4(ClampExposed(inputData.preExposureMultiplier * color.rgb), 1);
}

#endif
