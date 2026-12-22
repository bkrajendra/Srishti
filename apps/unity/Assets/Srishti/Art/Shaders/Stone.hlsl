#ifndef SRISHTI_STONE_INCLUDED
#define SRISHTI_STONE_INCLUDED

#include "Plant.hlsl"
#include "GroundTexture.hlsl"

struct StonePlace
{
    float3 position;
    float size;
    float4 turn;
};

StructuredBuffer<StonePlace> _Stones;
StructuredBuffer<uint> _Picked;
uint _PickedFrom;
/// Distances, for a stone of size 1, over which this version appears, and over which it goes.
float4 _Between;

half4 _Tone;
half _Gloss;
half _Moss;
half _Ore;
float _Scale;

#ifdef SHADOW_PASS
float3 _LightDirection;
#endif

struct StoneIn
{
    float3 position : POSITION;
    float3 normal : NORMAL;
    // Open sky, how far an edge sticks out.
    float4 colour : COLOR;
    uint instance : SV_InstanceID;
};

struct StoneOut
{
    float4 clip : SV_POSITION;
#ifndef SHADOW_PASS
    float3 world : TEXCOORD0;
    half3 normal : TEXCOORD1;
    // Open sky, edge, what has appeared, what has gone.
    half4 look : TEXCOORD2;
    half tint : TEXCOORD3;
    /// The place on the stone itself, in metres.
    float3 rock : TEXCOORD4;
#endif
};

float3 Rotated(float3 v, float4 q)
{
    return v + 2 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

StoneOut StoneVertex(StoneIn v)
{
    StoneOut o = (StoneOut)0;
    StonePlace stone = _Stones[_Picked[_PickedFrom + v.instance]];
    float3 world = stone.position + Rotated(v.position * stone.size, stone.turn);
#ifdef SHADOW_PASS
    o.clip = ApplyShadowClamping(TransformWorldToHClip(ApplyShadowBias(world, Rotated(v.normal, stone.turn), _LightDirection)));
#else
    o.world = world;
    o.clip = TransformWorldToHClip(world);
    o.normal = Rotated(v.normal, stone.turn);
    float away = distance(_WorldSpaceCameraPos, stone.position) / max(stone.size, 1e-3);
    o.look = half4(v.colour.rg, saturate((away - _Between.x) / (_Between.y - _Between.x)), saturate((away - _Between.z) / (_Between.w - _Between.z)));
    o.tint = Hash(stone.position.xz);
    o.rock = v.position * stone.size + o.tint * 9;
#endif
    return o;
}

#ifdef SHADOW_PASS
half4 StoneShadow(StoneOut o) : SV_Target
{
    return 0;
}
#else

void Cut(StoneOut o)
{
    float threshold = Threshold(o.clip.xy);
    clip(min(o.look.z - threshold, threshold - o.look.w) + 1e-4);
}

half4 StoneDepth(StoneOut o) : SV_Target
{
    Cut(o);
    return half4(PackNormalWSToTexture(normalize(o.normal)), 0);
}

half4 StoneColour(StoneOut o) : SV_Target
{
    float3 p = o.world;
    half3 up = normalize(o.normal);

    // The ground's own rock from three sides, at the same place and size on large rock as on the land.
    half3 share = pow(abs(up), 4);
    share /= share.x + share.y + share.z;
    share = max(share - 0.04, 0);
    share /= share.x + share.y + share.z;
    float scale = _Scale / TileMetres[CLIFF];
    float3 q = p * scale, qx = ddx(p) * scale, qy = ddy(p) * scale;
    half farShare = smoothstep(FAR_FROM, FAR_FULL, distance(p, _WorldSpaceCameraPos) * _Scale);
    half3 albedo = 0, normal = up;
    [branch] if (share.x > 0)
    {
        Ground g = SampleScaled(q.zy, qx.zy, qy.zy, CLIFF, farShare);
        albedo += g.colour * share.x;
        normal += half3(0, g.bump.y, g.bump.x) * (share.x * Bumpiness[CLIFF]);
    }
    [branch] if (share.y > 0)
    {
        Ground g = SampleScaled(q.xz, qx.xz, qy.xz, CLIFF, farShare);
        albedo += g.colour * share.y;
        normal += half3(g.bump.x, 0, g.bump.y) * (share.y * Bumpiness[CLIFF]);
    }
    [branch] if (share.z > 0)
    {
        Ground g = SampleScaled(q.xy, qx.xy, qy.xy, CLIFF, farShare);
        albedo += g.colour * share.z;
        normal += half3(g.bump.x, g.bump.y, 0) * (share.z * Bumpiness[CLIFF]);
    }
    normal = normalize(normal);
    albedo *= Tint[CLIFF] * _Tone.rgb * StoneTone(p);
    albedo *= lerp(0.85, 1.15, o.tint);
    // Dirt in the cracks, and edges worn bare.
    half edge = o.look.y * 2 - 1;
    albedo *= 1 + 0.2 * edge;

    half patch = ValueNoise(p.xz * 0.9 + p.y * 0.6) * 0.6 + ValueNoise(p.xz * 4.3 - p.y * 3) * 0.4;
    half moss = _Moss * smoothstep(0.45, 0.8, up.y * 0.6 + patch * 0.7 - edge * 0.25) * saturate((170 - p.y) / 40);
    albedo = lerp(albedo, half3(0.075, 0.1, 0.03) * (0.6 + 0.8 * patch), moss);

    half gloss = _Gloss;
    [branch] if (_Ore > 0)
    {
        // Copper shows as green crusts along cracks, with a little bare metal.
        float3 r = o.rock;
        half vein = abs(ValueNoise(r.xz * 3.1 + r.y * 2.3) - 0.5) + 0.25 * abs(ValueNoise(r.zy * 9.7 + r.x * 4.1) - 0.5);
        half crust = _Ore * smoothstep(0.17, 0.07, vein);
        albedo = lerp(albedo, lerp(half3(0.04, 0.22, 0.16), half3(0.11, 0.4, 0.3), patch), crust);
        half bare = _Ore * smoothstep(0.68, 0.76, ValueNoise(r.xy * 6.3 + r.z * 5));
        albedo = lerp(albedo, half3(0.5, 0.2, 0.09), bare * (1 - crust));
        gloss = lerp(gloss, 0.55, bare);
    }
    half snow = SnowAt(p) * smoothstep(0.42, 0.62, normal.y + (patch - 0.5) * 0.25);
    albedo = lerp(albedo, half3(0.8, 0.83, 0.88), snow);
    gloss = lerp(gloss, 0.3, snow);

    InputData input = (InputData)0;
    input.positionWS = p;
    input.positionCS = o.clip;
    input.normalWS = normal;
    input.viewDirectionWS = normalize(_WorldSpaceCameraPos - p);
    input.shadowCoord = TransformWorldToShadowCoord(p);
    input.bakedGI = AmbientFrom(normal);
    input.normalizedScreenSpaceUV = GetNormalizedScreenSpaceUV(o.clip);
    input.shadowMask = 1;
    input.preExposureMultiplier = GetPreExposureMultiplier();
    half4 lit = UniversalFragmentPBR(input, albedo, 0, half3(0, 0, 0), gloss, lerp(0.45, 1, o.look.x), half3(0, 0, 0), 1);
    half3 seen = ClampExposed(Hazed(lit.rgb * input.preExposureMultiplier, p, input.preExposureMultiplier));
    // Last on purpose: the driver of the Adreno 642L refuses this shader when dots are dropped before the rock is sampled.
    Cut(o);
    return half4(seen, 1);
}
#endif

#endif
