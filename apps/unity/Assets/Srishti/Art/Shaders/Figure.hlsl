#ifndef SRISHTI_FIGURE_INCLUDED
#define SRISHTI_FIGURE_INCLUDED

// People and animals. Colours are in the mesh, with the part they belong to in eighths in their alpha.
#include "Plant.hlsl"

CBUFFER_START(UnityPerMaterial)
// Share of light that is thrown back as from skin or fur, and how smooth each part is.
half4 _Gloss;
half4 _Rim;
CBUFFER_END

// What each figure's parts are multiplied by; FigureView sets them.
half4 _Parts[6];

#ifdef SHADOW_PASS
float3 _LightDirection;
#endif

struct FigureIn
{
    float3 position : POSITION;
    float3 normal : NORMAL;
    half4 colour : COLOR;
};

struct FigureOut
{
    float4 clip : SV_POSITION;
#ifndef SHADOW_PASS
    float3 world : TEXCOORD0;
    half3 normal : TEXCOORD1;
    half4 colour : TEXCOORD2;
#endif
};

FigureOut FigureVertex(FigureIn v)
{
    FigureOut o = (FigureOut)0;
    float3 world = TransformObjectToWorld(v.position);
    float3 normal = TransformObjectToWorldNormal(v.normal);
#ifdef SHADOW_PASS
    o.clip = ApplyShadowClamping(TransformWorldToHClip(ApplyShadowBias(world, normal, _LightDirection)));
#else
    o.world = world;
    o.clip = TransformWorldToHClip(world);
    o.normal = normal;
    uint part = min((uint)(v.colour.a * 8 + 0.5), 5);
    o.colour = half4(v.colour.rgb * _Parts[part].rgb, part == 0 ? _Gloss.x : part == 1 ? _Gloss.y : part == 5 ? 0.7 : _Gloss.z);
#endif
    return o;
}

#ifdef SHADOW_PASS
half4 FigureShadow(FigureOut o) : SV_Target
{
    return 0;
}
#else

half4 FigureDepth(FigureOut o) : SV_Target
{
    return half4(PackNormalWSToTexture(normalize(o.normal)), 0);
}

half4 FigureColour(FigureOut o) : SV_Target
{
    float3 p = o.world;
    half3 normal = normalize(o.normal);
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
    // Short hairs and skin catch the light at their edges.
    half edge = pow(1 - saturate(dot(normal, input.viewDirectionWS)), 4);
    half3 albedo = saturate(o.colour.rgb * (1 + edge * _Rim.rgb));
    half4 lit = UniversalFragmentPBR(input, albedo, 0, half3(0, 0, 0), o.colour.a, 1, half3(0, 0, 0), 1);
    return half4(ClampExposed(Hazed(lit.rgb * input.preExposureMultiplier, p, input.preExposureMultiplier)), 1);
}
#endif

#endif
