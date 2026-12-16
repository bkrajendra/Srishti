#ifndef SRISHTI_GROUND_TEXTURE_INCLUDED
#define SRISHTI_GROUND_TEXTURE_INCLUDED

// The ground's textures, for the land and for the rocks on it.
#include "Meadow.hlsl"

TEXTURE2D_ARRAY(_GroundColour);
TEXTURE2D_ARRAY(_GroundSurface);
SAMPLER(sampler_GroundColour);

// In the order of GroundLayer: grass, forest floor, cliff, scree, clay, wet sand, water bed, snow.
#define LAYERS 8
#define GRASS 0
#define FOREST 1
#define CLIFF 2
#define SCREE 3
#define EARTH 4
#define SNOW 7
static const float TileMetres[LAYERS] = { 4, 5.5, 17, 6, 4, 15, 4, 7 };
static const half Smoothness[LAYERS] = { 0.12, 0.1, 0.14, 0.1, 0.12, 0.26, 0.4, 0.3 };
static const half Bumpiness[LAYERS] = { 0.8, 0.9, 1.2, 1, 0.8, 0.8, 1, 0.6 };
// Corrects each scan to what it should look like in this world, such as greener grass and white snow.
static const half3 Tint[LAYERS] =
{
    GRASS_TINT, half3(0.46, 0.6, 0.5), half3(0.82, 0.98, 1.2), half3(1.5, 1.45, 1.35),
    half3(1.5, 1.6, 1.6), half3(0.95, 0.92, 0.85), half3(0.7, 0.7, 0.7), half3(2.6, 2.65, 2.75)
};
// How many times larger the texture is drawn far away, where the small one would blur to one colour.
#define FAR_SCALE 7.3
#define FAR_FROM 25.0
#define FAR_FULL 150.0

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

// Beds of lighter and darker rock, lying across whole mountains.
half3 StoneTone(float3 p)
{
    float bed = p.y + 9 * ValueNoise(p.xz / 45) + 1.5 * ValueNoise(p.xz / 8);
    half bands = ValueNoise(float2(bed / 3.1, 3.7)) * 0.6 + ValueNoise(float2(bed / 0.9, 9.1)) * 0.4;
    half broad = ValueNoise(p.xz / 70 + 11);
    return lerp(half3(0.74, 0.75, 0.78), half3(1.22, 1.15, 1.05), bands) * lerp(0.88, 1.1, broad);
}

// Share of snow on a level spot, about as GroundCover lays it on mountains.
half SnowAt(float3 p)
{
    return smoothstep(-9, 9, p.y - 240 + (ValueNoise(p.xz / 22) - 0.5) * 16);
}

#endif
