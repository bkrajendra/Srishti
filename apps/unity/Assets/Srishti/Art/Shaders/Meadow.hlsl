#ifndef SRISHTI_MEADOW_INCLUDED
#define SRISHTI_MEADOW_INCLUDED

// Colours that the ground and the plants on it share, so that grass grows out of its own ground.

/// Set by VegetationView: fresh, autumn, bare, dry; each 0 to 1.
float4 _SeasonLook;

#define GRASS_TINT half3(0.46, 0.66, 0.4)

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

/// Where people have worn the ground bare: set by TroddenView.
TEXTURE2D(_Trodden);
SAMPLER(sampler_Trodden);
float4 _TroddenScale;

/// Where in the map to look for a place in metres. People don't walk in circles.
float2 TroddenUV(float2 p)
{
    p += (float2(ValueNoise(p / 3.7), ValueNoise(p / 3.7 + 31)) - 0.5) * 4.5;
    return p * _TroddenScale.xy;
}

half BareAt(float2 p, half share)
{
    // With a ragged edge.
    return smoothstep(0.3, 0.7, share + (ValueNoise(p * 0.9) * 0.6 + ValueNoise(p * 3.7) * 0.4 - 0.5) * 0.7 * step(0.004, share) * (1 - share));
}

// Meadows and slopes are never one even colour.
half3 GroundTone(float2 p, half plants, half macro)
{
    half broad = ValueNoise(p / 190) * 0.6 + ValueNoise(p / 61 + 7) * 0.4 - 0.5;
    half fine = ValueNoise(p / 17 + 3) - 0.5;
    half3 tone = 1 + macro * (broad * 0.7 + fine * 0.25);
    tone *= lerp(half3(1, 1, 1), half3(1.3, 1.08, 0.8), saturate(broad * 2.4 + fine * 0.5) * plants * macro * 2);
    // Dry patches come first and stay longest.
    half dry = smoothstep(0, 1, saturate(_SeasonLook.w * 1.5 - 0.25 + broad * 0.8 + fine * 0.4)) * saturate(_SeasonLook.w * 4);
    half3 season = lerp(half3(1, 1, 1), half3(0.95, 1.12, 0.85), _SeasonLook.x);
    season = lerp(season, half3(1.7, 1.17, 1.15), dry);
    return tone * lerp(half3(1, 1, 1), season, plants);
}

#endif
