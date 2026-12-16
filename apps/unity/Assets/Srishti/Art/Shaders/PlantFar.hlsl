#ifndef SRISHTI_PLANT_FAR_INCLUDED
#define SRISHTI_PLANT_FAR_INCLUDED

#include "Plant.hlsl"

#define MODELS 8
/// For each model: height of the picture's middle, width of the picture, and where it takes over from the mesh.
float4 _FarModels[MODELS];
float4 _FarAutumn[MODELS];

TEXTURE2D(_Far);
SAMPLER(sampler_Far);
TEXTURE2D(_FarNormal);

struct FarOut
{
    float4 clip : SV_POSITION;
    float2 uv : TEXCOORD0;
    float3 world : TEXCOORD1;
    nointerpolation half4 autumn : TEXCOORD2;
    nointerpolation float4 plant : TEXCOORD3;
};

FarOut FarVertex(uint id : SV_VertexID)
{
    FarOut o = (FarOut)0;
    PlantPlace plant = _Plants[id / 6];
    uint model = (uint)plant.model;
    float4 shape = _FarModels[model];
    float3 middle = plant.position + float3(0, shape.x * plant.size, 0);
    float3 view = _WorldSpaceCameraPos - middle;
    float away = length(view);
    float appeared = saturate((distance(_WorldSpaceCameraPos, plant.position) - shape.z) / (shape.w - shape.z));
    o.clip = float4(2, 2, 2, 1);
    if (plant.size <= 0 || appeared <= 0) return o;
    view /= away;

    static const float2 corners[6] = { float2(0, 0), float2(0, 1), float2(1, 1), float2(0, 0), float2(1, 1), float2(1, 0) };
    float2 corner = corners[id % 6];
    float3 right = normalize(cross(float3(0, 1, 0), view) + float3(1e-5, 0, 0));
    float3 up = cross(view, right);
    // Unity's right-hand side as seen from in front of the quad.
    float3 world = middle + (right * (corner.x - 0.5) + up * (corner.y - 0.5)) * shape.y * plant.size;
    float high = max(middle.y + 0.5 * shape.y * plant.size * 0.8 - plant.position.y, 0);
    world.xz += WindWay * corner.y * high * 0.006 * Gust(plant.position.xz);

    // Every plant changes pictures at its own angle, so woods never change all at once.
    float own = frac(plant.tint * 13.7);
    float lift = degrees(asin(clamp(view.y, 0, 1)));
    float row = lift < 25 ? lift / 25 : lift < 50 ? 1 + (lift - 25) / 25 : 2 + (lift - 50) / 30;
    row = min(floor(row + own), 3);
    float3 local = TurnedBack(view, plant.turn);
    float side = atan2(-local.x, local.z) / 1.5707963;
    side = fmod(floor(side + 4 + frac(plant.tint * 31.1)), 4);
    float2 cell = float2(model % 4 * 4 + side, (1 - model / 4) * 4 + row);
    o.uv = (cell + corner) / float2(16, 8);

    o.world = world;
    o.clip = TransformWorldToHClip(world);
    // Slopes behind a tree must not cut its picture: it counts as a little nearer than it is.
    float4 nearer = TransformWorldToHClip(world + view * shape.y * plant.size * 0.3);
    o.clip.z = nearer.z / nearer.w * o.clip.w;
    o.autumn = _FarAutumn[model];
    o.plant = float4(plant.turn, plant.tint, appeared);
    return o;
}

half4 FarPicture(FarOut o, out half4 surface)
{
    half4 picture = SAMPLE_TEXTURE2D(_Far, sampler_Far, o.uv);
    clip(min(picture.a - 0.4, o.plant.w - Threshold(o.clip.xy)));
    surface = SAMPLE_TEXTURE2D(_FarNormal, sampler_Far, o.uv);
    // Fallen leaves leave holes of about a twig's size.
    half falls = _SeasonLook.z * o.autumn.a * surface.a;
    clip(ValueNoise(o.uv * float2(16, 8) * 34 + o.plant.z * 50) - falls * 0.92);
    half3 n = surface.rgb * 2 - 1;
    // From Blender's axes to Unity's.
    surface.xyz = normalize(Turned(half3(-n.x, n.z, -n.y), o.plant.xy) + half3(0, 1e-3, 0));
    return picture;
}

half4 FarDepth(FarOut o) : SV_Target
{
    half4 surface;
    FarPicture(o, surface);
    return half4(PackNormalWSToTexture(surface.xyz), 0);
}

half4 FarColour(FarOut o) : SV_Target
{
    half4 surface;
    half3 albedo = FarPicture(o, surface).rgb;
    albedo = LeafColour(albedo, surface.a, o.plant.z, o.autumn.rgb);
    return half4(LitPlant(albedo, surface.xyz, 0.85, 0.6 * surface.a, 0.02, o.world, GetNormalizedScreenSpaceUV(o.clip), o.clip), 1);
}

#endif
