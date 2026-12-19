#ifndef SRISHTI_PLANT_INCLUDED
#define SRISHTI_PLANT_INCLUDED

// What all plants share: where they stand, wind, fading between versions, and light on leaves.
#include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
#include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"
#include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareExposureTexture.hlsl"
#include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/PackNormalsTexture.hlsl"
#include "Meadow.hlsl"
#include "Haze.hlsl"

struct PlantPlace
{
    float3 position;
    float size;
    // Cosine and sine of its turn.
    float2 turn;
    float tint;
    float model;
};

StructuredBuffer<PlantPlace> _Plants;

static const float2 WindWay = float2(0.91, 0.41);

// Of length 1, or 0 for nothing at all. normalize() gives no number then: Direct3D drops such a dot when it
// clamps the colour, but WebGPU keeps it, and bloom spreads it into a white patch.
float3 Unit(float3 v)
{
    return v * rsqrt(max(dot(v, v), 1e-20));
}

float3 Turned(float3 v, float2 turn)
{
    return float3(v.x * turn.x + v.z * turn.y, v.y, v.z * turn.x - v.x * turn.y);
}

float3 TurnedBack(float3 v, float2 turn)
{
    return Turned(v, float2(turn.x, -turn.y));
}

// Gusts that wander over the land, 0 to 1.
float Gust(float2 place)
{
    float t = _Time.y;
    float along = dot(place, WindWay), across = dot(place, float2(-WindWay.y, WindWay.x));
    return 0.5 + 0.28 * sin(along * 0.07 - t * 0.9 + 1.7 * sin(across * 0.031 + t * 0.13)) + 0.22 * sin(along * 0.19 - t * 2.1 + across * 0.05);
}

/// Each screen dot has its own threshold, so two versions of a plant can share the dots between them.
float Threshold(float2 pixel)
{
    return InterleavedGradientNoise(pixel, 0);
}

// Sky from above, ground from below, as SkyView sets them.
half3 AmbientFrom(half3 normal)
{
    half3 side = unity_AmbientEquator.rgb;
    return (normal.y > 0 ? lerp(side, unity_AmbientSky.rgb, normal.y) : lerp(side, unity_AmbientGround.rgb, -normal.y));
}

// Each plant is a little different, turns at its own time, and gets young leaves in spring.
half3 LeafColour(half3 albedo, half leaf, half tint, half3 autumn)
{
    half bright = dot(albedo, half3(0.3, 0.6, 0.1));
    // A summer wood is duller than a single leaf against the light.
    albedo = lerp(bright, albedo, 0.84) * half3(1.12, 0.98, 1);
    half3 own = albedo * lerp(half3(0.82, 0.9, 0.9), half3(1.25, 1.1, 0.9), tint);
    own = lerp(own, albedo * half3(1.5, 1.45, 0.9), _SeasonLook.x * 0.7);
    half turned = smoothstep(0, 1, saturate(_SeasonLook.y * 1.7 - tint * 0.7));
    half3 other = lerp(autumn, autumn * half3(1.15, 0.62, 0.6), frac(tint * 7.3)) * bright * 6.5;
    // The last leaves of winter are brown.
    other *= lerp(half3(1, 1, 1), half3(0.4, 0.42, 0.6), _SeasonLook.z);
    // Evergreens have no autumn colour.
    return lerp(own, other, turned * leaf * step(0.001, autumn.r));
}

half3 LitPlant(half3 albedo, half3 normal, half open, half through, half gloss, float3 p, float2 screen)
{
    half3 view = normalize(_WorldSpaceCameraPos - p);
    Light light = GetMainLight(TransformWorldToShadowCoord(p));
    half shadow = light.shadowAttenuation;
    half indirect = lerp(0.75, 1, open);
#ifdef _SCREEN_SPACE_OCCLUSION
    AmbientOcclusionFactor hidden = GetScreenSpaceAmbientOcclusion(screen, false);
    // Leaves are thin and hide less than the solid things this is meant for.
    indirect *= lerp(1, hidden.indirectAmbientOcclusion, 0.6);
    shadow *= lerp(1, hidden.directAmbientOcclusion, 0.6);
#endif
    half facing = dot(normal, light.direction);
    half front = saturate((facing + 0.25) / 1.25);
    // Leaves against the sun glow yellow-green.
    half behind = through * (0.35 * saturate(0.4 - facing) + 0.9 * pow(saturate(dot(-view, light.direction)), 4));
    half3 sun = light.color * shadow * lerp(0.6, 1, open);
    half3 lit = albedo * (sun * front + AmbientFrom(normal) * indirect * (1 + 0.7 * through));
    lit += albedo * half3(1.5, 1.35, 0.45) * sun * behind;
    half3 halfway = normalize(light.direction + view);
    lit += sun * gloss * pow(saturate(dot(normal, halfway)), 24) * front;
    half exposure = GetPreExposureMultiplier();
    return ClampExposed(Hazed(lit * exposure, p, exposure));
}

#endif
