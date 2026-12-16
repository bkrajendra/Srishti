#ifndef SRISHTI_HAZE_INCLUDED
#define SRISHTI_HAZE_INCLUDED

// The sky's colours and the air between the camera and the land. Set by SkyView; the sky itself uses the
// same ones, so far land fades into exactly the sky behind it.
float4 _SkyZenith;
float4 _SkyHorizon;
float4 _SkyGlow;
/// Towards the sun; towards the moon.
float4 _SkySun;
float4 _SkyMoon;
float4 _SkyMoonLight;
/// Haze lost per metre, one over the height it thins out in, the same two for mist.
float4 _Air;
/// Height of the valley floors, where mist lies.
float _AirFloor;

// What the sun adds to the sky around it: wide along the horizon, tight at the sun.
half3 SunGlow(half3 way, half wide)
{
    half along = saturate(dot(way, _SkySun.xyz) * 0.5 + 0.5);
    half low = 1 - saturate(way.y);
    half a = along * along;
    a *= a;
    half tight = a * a;
    tight *= tight * tight;
    half moon = saturate(dot(way, _SkyMoon.xyz));
    moon *= moon;
    moon *= moon;
    return _SkyGlow.rgb * (wide * a * low * low * low + 0.55 * tight) + _SkyMoonLight.rgb * 0.1 * moon * moon;
}

half3 ClearSky(half3 way)
{
    half up = saturate(way.y);
    // The side away from a low sun is darker.
    half3 horizon = _SkyHorizon.rgb;
    half3 sky = lerp(horizon, _SkyZenith.rgb, 1 - exp(-4.2 * up));
    return sky + SunGlow(way, 0.6);
}

// Metres of air of full thickness on the way from the camera.
float AirBetween(float cameraHeight, float rise, float away, float thinning)
{
    float x = rise * thinning;
    float mean = abs(x) < 1e-3 ? 1 : (1 - exp(-x)) / x;
    return away * exp(-max(cameraHeight, 0) * thinning) * mean;
}

// The land seen through the air. Blue is lost first, and comes back as the colour of the air.
half3 Hazed(half3 colour, float3 p, half brightness)
{
    float3 way = p - _WorldSpaceCameraPos;
    float away = length(way);
    way /= max(away, 1e-3);
    float from = _WorldSpaceCameraPos.y - _AirFloor;
    float haze = _Air.x * AirBetween(from, way.y * away, away, _Air.y);
    float mist = _Air.z * AirBetween(from, way.y * away, away, _Air.w);
    half3 left = exp(-min(haze * half3(0.7, 1, 1.45) + mist, 40));
    half3 air = _SkyHorizon.rgb + SunGlow(half3(way.x, max(way.y, 0), way.z), 0.6);
    return colour * left + air * brightness * (1 - left);
}

#endif
