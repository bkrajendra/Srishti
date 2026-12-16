#ifndef SRISHTI_PLANT_NEAR_INCLUDED
#define SRISHTI_PLANT_NEAR_INCLUDED

#include "Plant.hlsl"

StructuredBuffer<uint> _Picked;
uint _PickedFrom;
/// Distances over which this version of the plant appears, and over which it goes.
float4 _Between;
/// Autumn colour of its leaves, and the share that fall.
float4 _Autumn;

TEXTURE2D(_Picture);
SAMPLER(sampler_Picture);
TEXTURE2D(_Surface);
SAMPLER(sampler_Surface);
float4 _Picture_TexelSize;

#ifdef SHADOW_PASS
float3 _LightDirection;
#endif

struct PlantIn
{
    float3 position : POSITION;
    float3 normal : NORMAL;
    float2 uv : TEXCOORD0;
    // Open sky, branch number, freedom to move, twig number.
    float4 colour : COLOR;
    uint instance : SV_InstanceID;
};

struct PlantOut
{
    float4 clip : SV_POSITION;
    float2 uv : TEXCOORD0;
#ifndef SHADOW_PASS
    float3 world : TEXCOORD1;
    half3 normal : TEXCOORD2;
    // Open sky, tint, what has appeared, what has gone.
    half4 look : TEXCOORD3;
#endif
};

float3 Swayed(float3 p, float3 local, PlantPlace plant, float4 data)
{
    float t = _Time.y;
    float gust = Gust(plant.position.xz);
    float up = max(p.y - plant.position.y, 0);
    p.xz += WindWay * (up * up * 0.0007 * (0.3 + gust) + up * 0.004 * sin(t * 1.3 + plant.tint * 40));
    float free = data.b;
    float branch = t * 1.9 + data.g * 6.28 + plant.tint * 20;
    p += float3(0.6, 0.8, 0.4) * sin(branch) * free * (0.02 + 0.05 * gust) * plant.size;
    p += float3(0.7, 0.5, -0.6) * sin(t * 6.3 + dot(local, 3.1)) * free * 0.016 * (0.4 + gust);
    return p;
}

PlantOut PlantVertex(PlantIn v)
{
    PlantOut o = (PlantOut)0;
    PlantPlace plant = _Plants[_Picked[_PickedFrom + v.instance]];
    o.uv = v.uv;
#ifdef _LEAVES
    // Fallen leaves: the whole twig is folded away.
    float falls = _SeasonLook.z * _Autumn.a;
#ifdef SHADOW_PASS
    // Shadows are drawn with few, large twigs. Leaving some out lets the sun through as real leaves do.
    if (frac(v.colour.a * 37 + plant.tint) < 0.38) falls = 2;
#endif
    if (v.colour.a < falls || plant.size <= 0)
#else
    if (plant.size <= 0)
#endif
    {
        o.clip = float4(2, 2, 2, 1);
        return o;
    }
    float3 world = plant.position + Turned(v.position, plant.turn) * plant.size;
    world = Swayed(world, v.position, plant, v.colour);
#ifdef SHADOW_PASS
    o.clip = ApplyShadowClamping(TransformWorldToHClip(ApplyShadowBias(world, _LightDirection, _LightDirection)));
#else
    o.world = world;
    o.clip = TransformWorldToHClip(world);
    o.normal = Turned(v.normal, plant.turn);
    float away = distance(_WorldSpaceCameraPos, plant.position);
    o.look = half4(v.colour.r, plant.tint, saturate((away - _Between.x) / (_Between.y - _Between.x)), saturate((away - _Between.z) / (_Between.w - _Between.z)));
#endif
    return o;
}

void Cut(PlantOut o, half alpha)
{
#ifdef _LEAVES
    clip(alpha - 0.4);
#endif
#ifndef SHADOW_PASS
    float threshold = Threshold(o.clip.xy);
    clip(min(o.look.z - threshold, threshold - o.look.w) + 1e-4);
#ifdef _LEAVES
    // A camera inside a crown sees out of it.
    clip(saturate((distance(o.world, _WorldSpaceCameraPos) - 0.5) / 0.9) - threshold);
#endif
#endif
}

#ifdef SHADOW_PASS
half4 PlantShadow(PlantOut o) : SV_Target
{
#ifdef _LEAVES
    Cut(o, SAMPLE_TEXTURE2D(_Picture, sampler_Picture, o.uv).a);
#endif
    return 0;
}
#else

half3 Bumped(half3 normal, half2 slope, float3 p, float2 uv)
{
    float3 px = ddx(p), py = ddy(p);
    float2 ux = ddx(uv), uy = ddy(uv);
    float3 across = cross(py, normal), up = cross(normal, px);
    float3 t = across * ux.x + up * uy.x, b = across * ux.y + up * uy.y;
    float size = rsqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
    return normalize(normal + (t * slope.x + b * slope.y) * size);
}

half4 PlantDepth(PlantOut o) : SV_Target
{
#ifdef _LEAVES
    Cut(o, SAMPLE_TEXTURE2D(_Picture, sampler_Picture, o.uv).a);
#else
    Cut(o, 1);
#endif
    return half4(PackNormalWSToTexture(normalize(o.normal)), 0);
}

half4 PlantColour(PlantOut o) : SV_Target
{
    half4 picture = SAMPLE_TEXTURE2D(_Picture, sampler_Picture, o.uv);
    Cut(o, picture.a);
    half3 normal = normalize(o.normal);
    half3 albedo = picture.rgb;
    half tint = o.look.y;
#ifdef _LEAVES
    half4 surface = SAMPLE_TEXTURE2D(_Surface, sampler_Surface, o.uv);
    normal = Bumped(normal, (surface.rg * 2 - 1) * 0.55, o.world, o.uv);
    half through = surface.a;
    albedo = LeafColour(albedo, through, tint, _Autumn.rgb);
    half gloss = 0.05;
#else
    float2 d = _Picture_TexelSize.xy * 2;
    half east = SAMPLE_TEXTURE2D(_Picture, sampler_Picture, o.uv + float2(d.x, 0)).a;
    half north = SAMPLE_TEXTURE2D(_Picture, sampler_Picture, o.uv + float2(0, d.y)).a;
    normal = Bumped(normal, half2(picture.a - east, picture.a - north) * 5, o.world, o.uv);
    albedo *= 0.8 + 0.4 * tint;
    half through = 0, gloss = 0.01;
#endif
    return half4(LitPlant(albedo, normal, o.look.x, through, gloss, o.world, GetNormalizedScreenSpaceUV(o.clip), o.clip), 1);
}
#endif

#endif
