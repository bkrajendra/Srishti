#ifndef SRISHTI_GRASS_INCLUDED
#define SRISHTI_GRASS_INCLUDED

#include "Plant.hlsl"

#define PATCH_METRES 5.0

/// Corner of each patch, east and north in metres.
StructuredBuffer<float2> _Patches;
uint _PatchesFrom;
/// The block of land the patches lie on: its corner, its lowest height, and its size.
float4 _LandCorner;
float4 _LandSize;
/// Where this version of the grass begins and ends, in metres from the camera.
float4 _Between;
half _Macro;

TEXTURE2D(_LandHeights);
TEXTURE2D(_CoverA);
TEXTURE2D(_CoverB);
SAMPLER(sampler_linear_clamp);
TEXTURE2D_ARRAY(_GroundColour);
SAMPLER(sampler_GroundColour);

struct GrassIn
{
    // Root east and north within the patch, and how far up the blade.
    float3 root : POSITION;
    // Which way it faces (x, z), and how far it leans.
    float3 way : NORMAL;
    // Half its width here, its height, two numbers of its own.
    float4 blade : TEXCOORD0;
    uint instance : SV_InstanceID;
};

struct GrassOut
{
    float4 clip : SV_POSITION;
    float3 world : TEXCOORD0;
    half3 normal : TEXCOORD1;
    half3 colour : TEXCOORD2;
    half2 open : TEXCOORD3;
};

float2 LandUV(float2 uv, float samples)
{
    return (uv * (samples - 1) + 0.5) / samples;
}

/// Between the four nearest samples. WebGPU does not filter 16 bit heights by itself.
float LandHeight(float2 uv)
{
    float2 at = saturate(uv) * 256;
    int2 low = min((int2)at, 255);
    float2 t = at - low;
    float2 south = float2(LOAD_TEXTURE2D_LOD(_LandHeights, low, 0).r, LOAD_TEXTURE2D_LOD(_LandHeights, low + int2(1, 0), 0).r);
    float2 north = float2(LOAD_TEXTURE2D_LOD(_LandHeights, low + int2(0, 1), 0).r, LOAD_TEXTURE2D_LOD(_LandHeights, low + int2(1, 1), 0).r);
    float2 across = lerp(south, north, t.y);
    return lerp(across.x, across.y, t.x);
}

GrassOut GrassVertex(GrassIn v)
{
    GrassOut o = (GrassOut)0;
    o.clip = float4(2, 2, 2, 1);
    float2 corner = _Patches[_PatchesFrom + v.instance];
    // Quarter turns, so that neighbouring patches differ.
    float2 local = v.root.xy - PATCH_METRES / 2;
    float2 way = v.way.xz;
    uint turn = (uint)(Hash(corner) * 4);
    if (turn & 1) { local = float2(-local.y, local.x); way = float2(-way.y, way.x); }
    if (turn & 2) { local = -local; way = -way; }
    float2 place = corner + PATCH_METRES / 2 + local;

    float away = distance(_WorldSpaceCameraPos.xz, place);
    float own = v.blade.z;
    // Blades go one by one, each at its own distance.
    if (away < lerp(_Between.x, _Between.y, own) || away > lerp(_Between.z, _Between.w, own)) return o;

    float2 uv = (place - _LandCorner.xz) / _LandSize.xz;
    float2 coverUV = LandUV(uv, 256);
    half4 cover = SAMPLE_TEXTURE2D_LOD(_CoverA, sampler_linear_clamp, coverUV, 0);
    half wet = SAMPLE_TEXTURE2D_LOD(_CoverB, sampler_linear_clamp, coverUV, 0).g;
    // Thick on grass, thin in woods, sparse on clay and at the edges of sand.
    float grows = saturate(cover.r * 1.15 - cover.b - wet) + cover.g * 0.22;
    if (_TroddenScale.x > 0) grows *= 1 - BareAt(place, SAMPLE_TEXTURE2D_LOD(_Trodden, sampler_linear_clamp, TroddenUV(place), 0).r);
    float clump = ValueNoise(place * 0.35) * 0.6 + ValueNoise(place * 1.3 + 9) * 0.4;
    if (v.blade.w > grows * (0.55 + 0.75 * clump)) return o;

    float ground = _LandCorner.y + LandHeight(uv) * _LandSize.y;
    float meadow = ValueNoise(place / 23 + 5);
    float tall = v.blade.y * (0.45 + 0.75 * clump) * (0.55 + 0.8 * meadow) * lerp(0.55, 1, saturate(grows * 1.2));
    tall *= 1 - 0.35 * _SeasonLook.w;
    float t = v.root.z;
    float gust = Gust(place);
    float lean = v.way.y * (0.6 + 0.4 * _SeasonLook.w);
    float2 over = way * lean + WindWay * (0.12 + 0.4 * gust + 0.07 * sin(_Time.y * 4.5 + own * 30 + dot(place, 1.7)));
    float2 bend = over * t * t * tall;
    float3 world = float3(place.x, ground - 0.02, place.y);
    world.xz += bend;
    world.y += tall * t * rsqrt(1 + dot(over, over) * t * t);
    float2 side = float2(way.y, -way.x);
    world.xz += side * v.blade.x * (1 + away * 0.035);

    o.world = world;
    o.clip = TransformWorldToHClip(world);
    // Blades are lit much like the ground they cover.
    o.normal = normalize(float3(way.x * 0.35 + side.x * sign(v.blade.x) * 0.3, 1, way.y * 0.35 + side.y * sign(v.blade.x) * 0.3));
    half3 base = SAMPLE_TEXTURE2D_ARRAY_LOD(_GroundColour, sampler_GroundColour, place / 4, 0, 6).rgb * GRASS_TINT;
    base *= GroundTone(place, 1, _Macro);
    // Some blades are paler or already dry.
    half3 blade = base * lerp(half3(0.85, 1.12, 0.75), half3(1.2, 1.25, 0.9), own * own);
    half straw = step(0.96 - 0.33 * _SeasonLook.w, frac(own * 17.3));
    blade = lerp(blade, dot(base, 0.45) * half3(2.1, 1.65, 0.95), straw);
    half farther = saturate(away / _Between.w);
    o.colour = lerp(blade, base * 1.1, farther * farther) * lerp(lerp(0.5, 1, farther), 1.15, t);
    o.open = half2(lerp(lerp(0.45, 1, farther), 1, t), 0.5 * t);
    return o;
}

half4 GrassDepth(GrassOut o) : SV_Target
{
    return half4(PackNormalWSToTexture(normalize(o.normal)), 0);
}

half4 GrassColour(GrassOut o) : SV_Target
{
    return half4(LitPlant(o.colour, normalize(o.normal), o.open.x, o.open.y, 0.015, o.world, GetNormalizedScreenSpaceUV(o.clip)), 1);
}

#endif
