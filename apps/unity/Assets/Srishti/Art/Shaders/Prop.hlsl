#ifndef SRISHTI_PROP_INCLUDED
#define SRISHTI_PROP_INCLUDED

// Things made by code: their colours and surfaces are in the mesh, as Sketch.cs writes them.
#include "Plant.hlsl"
#include "GroundTexture.hlsl"

struct PropPlace
{
    float3 position;
    float size;
    float4 turn;
};

StructuredBuffer<PropPlace> _Stones;
StructuredBuffer<uint> _Picked;
uint _PickedFrom;
/// Distances, for a thing of size 1, over which it appears and goes.
float4 _Between;

#ifdef SHADOW_PASS
float3 _LightDirection;
#endif

// As in Surface in Sketch.cs.
#define WOOD 0
#define THATCH 1
#define BRICK 2
#define SOIL 3
#define STONE 4
#define LEAF 5
#define FRUIT 6

struct PropIn
{
    float3 position : POSITION;
    float3 normal : NORMAL;
    // Metres across and along the face.
    float2 across : TEXCOORD0;
    // Colour, and the surface in eighths.
    float4 colour : COLOR;
    uint instance : SV_InstanceID;
};

struct PropOut
{
    float4 clip : SV_POSITION;
#ifndef SHADOW_PASS
    float3 world : TEXCOORD0;
    half3 normal : TEXCOORD1;
    float3 across : TEXCOORD2;
    half4 colour : TEXCOORD3;
    // Own tint, what has gone.
    half2 look : TEXCOORD4;
#endif
};

float3 Rotated(float3 v, float4 q)
{
    return v + 2 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

PropOut PropVertex(PropIn v)
{
    PropOut o = (PropOut)0;
    PropPlace place = _Stones[_Picked[_PickedFrom + v.instance]];
    float3 world = place.position + Rotated(v.position * place.size, place.turn);
    uint surface = (uint)(v.colour.a * 8 + 0.5);
    if (surface == LEAF)
    {
        float up = max(v.position.y, 0);
        world.xz += WindWay * (up * up * (0.02 + 0.07 * Gust(place.position.xz) + 0.012 * sin(_Time.y * 4 + dot(world.xz, 2.3))));
    }
#ifdef SHADOW_PASS
    o.clip = ApplyShadowClamping(TransformWorldToHClip(ApplyShadowBias(world, Rotated(v.normal, place.turn), _LightDirection)));
#else
    o.world = world;
    o.clip = TransformWorldToHClip(world);
    o.normal = Rotated(v.normal, place.turn);
    // Grain and bricks differ from one building to the next.
    half own = Hash(place.position.xz);
    o.across = float3(v.across * place.size + own * 7, v.colour.a * 8);
    o.colour = half4(v.colour.rgb, v.position.y);
    float away = distance(_WorldSpaceCameraPos, place.position) / max(place.size, 1e-3);
    o.look = half2(own, saturate((away - _Between.z) / (_Between.w - _Between.z)));
#endif
    return o;
}

#ifdef SHADOW_PASS
half4 PropShadow(PropOut o) : SV_Target
{
    return 0;
}
#else

void Cut(PropOut o)
{
    clip(Threshold(o.clip.xy) - o.look.y + 1e-4);
}

half4 PropDepth(PropOut o) : SV_Target
{
    Cut(o);
    return half4(PackNormalWSToTexture(Unit(o.normal)), 0);
}

// A pattern of this many metres fades out before it gets finer than the screen's dots.
half Seen(float2 dots, float metres)
{
    return saturate(1.5 - 2 * max(dots.x, dots.y) / metres);
}

half3 Roughened(half3 normal, float3 p, half height)
{
    float3 px = ddx(p), py = ddy(p);
    float3 a = cross(py, normal), b = cross(normal, px);
    float det = dot(px, a);
    float3 slope = sign(det) * (ddx(height) * a + ddy(height) * b);
    // Seen from its edge a face has no area to take a slope from.
    return Unit(max(abs(det), 1e-9) * normal - slope);
}

// The ground's own texture from the side that faces most, as a share of its mean colour.
half3 Textured(float3 p, half3 normal, uint layer, float scale, out half height)
{
    half3 side = abs(normal);
    float2 uv = (side.y > 0.6 ? p.xz : side.x > side.z ? p.zy : p.xy) * scale / TileMetres[layer];
    half3 colour = SAMPLE_TEXTURE2D_ARRAY(_GroundColour, sampler_GroundColour, uv, layer).rgb;
    height = SAMPLE_TEXTURE2D_ARRAY(_GroundSurface, sampler_GroundColour, uv, layer).b;
    return colour / max(SAMPLE_TEXTURE2D_ARRAY_LOD(_GroundColour, sampler_GroundColour, uv, layer, 10).rgb, 0.01);
}

half4 PropColour(PropOut o) : SV_Target
{
    Cut(o);
    float3 p = o.world;
    half3 normal = Unit(o.normal);
    half3 albedo = o.colour.rgb * lerp(0.88, 1.12, o.look.x);
    float2 at = o.across.xy, dots = fwidth(o.across.xy);
    uint surface = (uint)(o.across.z + 0.5);
    half gloss = 0.08, height = 0, through = 0;

    [branch] if (surface == WOOD)
    {
        half grain = ValueNoise(at * float2(45, 2.2)) * Seen(dots, 0.04) + ValueNoise(at * float2(14, 0.9) + 5) * Seen(dots, 0.12);
        albedo *= 0.62 + 0.4 * grain;
        height = grain * 0.004;
        // Old wood turns grey.
        albedo = lerp(albedo, dot(albedo, half3(0.3, 0.6, 0.1)), 0.35 * ValueNoise(at * 1.3));
    }
    else [branch] if (surface == THATCH)
    {
        half seen = Seen(dots, 0.05);
        half straw = lerp(0.5, ValueNoise(at * float2(55, 3.5)), seen);
        // Laid in rows, each over the one below.
        half row = frac(at.y / 0.42 + 0.35 * ValueNoise(float2(at.x * 2.3, floor(at.y / 0.42))));
        half rows = Seen(dots, 0.42);
        albedo *= (0.55 + 0.75 * straw) * lerp(1, lerp(0.62, 1.12, smoothstep(0, 0.35, row)), rows);
        albedo = lerp(albedo, half3(0.16, 0.14, 0.12), 0.45 * ValueNoise(p.xz * 0.9 + p.y));
        height = straw * 0.012 * seen;
    }
    else [branch] if (surface == BRICK)
    {
        const float2 size = float2(0.38, 0.17);
        float2 cell = at / size;
        cell.x += 0.5 * fmod(abs(floor(cell.y)), 2);
        float2 edge = min(frac(cell), 1 - frac(cell)) * size;
        half seen = Seen(dots, 0.1);
        half joint = (1 - smoothstep(0.004, 0.014, min(edge.x, edge.y))) * seen;
        half brick = Hash(floor(cell) + 3.7);
        albedo *= lerp(1, 0.72 + 0.56 * brick, seen) * (0.8 + 0.4 * ValueNoise(at * 3.1));
        albedo = lerp(albedo, half3(0.2, 0.16, 0.12), joint * 0.8);
        height = -joint * 0.008 + 0.002 * ValueNoise(at * 60) * seen;
        // Rain splashes earth against the foot of the wall.
        albedo = lerp(albedo, half3(0.12, 0.08, 0.055), 0.6 * saturate(0.5 - o.colour.a * 1.1 + 0.3 * ValueNoise(at * 5)));
    }
    else [branch] if (surface == SOIL)
    {
        half bump;
        albedo *= Textured(p, normal, EARTH, 1.4, bump);
        height = bump * 0.04;
    }
    else [branch] if (surface == STONE)
    {
        half bump;
        albedo *= Textured(p, normal, CLIFF, 7, bump);
        height = bump * 0.02;
    }
    else [branch] if (surface == LEAF)
    {
        normal = normalize(normal + half3(0, 1.5, 0));
        albedo = lerp(albedo, dot(albedo, 0.4) * half3(1.9, 1.5, 0.8), 0.7 * _SeasonLook.w);
        through = 0.5;
    }
    else if (surface == FRUIT) gloss = 0.5;

    if (height != 0) normal = Roughened(normal, p, height);

    InputData input = (InputData)0;
    input.positionWS = p;
    input.positionCS = o.clip;
    input.normalWS = normal;
    input.viewDirectionWS = normalize(_WorldSpaceCameraPos - p);
    input.shadowCoord = TransformWorldToShadowCoord(p);
    input.bakedGI = AmbientFrom(normal) * (1 + through);
    input.normalizedScreenSpaceUV = GetNormalizedScreenSpaceUV(o.clip);
    input.shadowMask = 1;
    input.preExposureMultiplier = GetPreExposureMultiplier();
    half4 lit = UniversalFragmentPBR(input, albedo, 0, half3(0, 0, 0), gloss, 1, half3(0, 0, 0), 1);
    return half4(ClampExposed(Hazed(lit.rgb * input.preExposureMultiplier, p, input.preExposureMultiplier)), 1);
}
#endif

#endif
