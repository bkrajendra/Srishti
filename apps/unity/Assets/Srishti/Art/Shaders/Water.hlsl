#ifndef SRISHTI_WATER_INCLUDED
#define SRISHTI_WATER_INCLUDED

TEXTURE2D(_Waves);
SAMPLER(sampler_Waves);

CBUFFER_START(UnityPerMaterial)
half4 _Absorb;
half4 _Murk;
half _Roughness;
half _Refraction;
half _Foam;
CBUFFER_END

#ifdef _FINE_WATER
#define REFLECTION_STEPS 24
#define REFLECTION_GROWTH 1.22
#else
#define REFLECTION_STEPS 12
#define REFLECTION_GROWTH 1.5
#endif

struct WaterIn
{
    float3 positionOS : POSITION;
    float2 flow : TEXCOORD0;
};

struct WaterVaryings
{
    float4 positionCS : SV_POSITION;
    float3 positionWS : TEXCOORD0;
    float2 flow : TEXCOORD1;
};

WaterVaryings WaterVertex(WaterIn v)
{
    WaterVaryings o;
    o.positionWS = TransformObjectToWorld(v.positionOS);
    o.positionCS = TransformWorldToHClip(o.positionWS);
    o.flow = v.flow;
    return o;
}

half3 Waves(float2 uv)
{
    half3 s = SAMPLE_TEXTURE2D(_Waves, sampler_Waves, uv).rgb;
    return half3(s.rg * 2 - 1, s.b);
}

// Carries the pattern along with the water. Bends would stretch it without end, so two copies take turns
// to start afresh while the other one shows.
half3 Carried(float2 p, float2 flow, float metres, float seconds)
{
    float time = _Time.y / seconds;
    float a = frac(time), b = frac(time + 0.5);
    float2 far = flow * seconds;
    half3 first = Waves((p - far * (a - 0.5)) / metres + floor(time) * 0.37);
    half3 second = Waves((p - far * (b - 0.5)) / metres + floor(time + 0.5) * 0.37 + 0.5);
    return lerp(first, second, abs(a * 2 - 1));
}

float3 ScenePosition(float2 uv)
{
    float depth = SampleSceneDepth(uv);
#if !UNITY_REVERSED_Z
    depth = lerp(UNITY_NEAR_CLIP_VALUE, 1, depth);
#endif
    return ComputeWorldSpacePosition(uv, depth, UNITY_MATRIX_I_VP);
}

half3 Sky(half3 direction)
{
    // Waves never mirror what lies below the horizon.
    direction.y = max(direction.y, 0.02);
    return GlossyEnvironmentReflection(direction, 0.08, 1, true) * GetPreExposureMultiplier();
}

// Follows the mirrored ray through what the camera already sees; the sky where it meets nothing.
half3 Mirrored(float3 from, half3 direction, float jitter)
{
    half3 sky = Sky(direction);
    float travelled = 0.4 + jitter, stride = 0.8;
    float2 found = 0;
    half share = 0;
    [loop] for (int i = 0; i < REFLECTION_STEPS; i++)
    {
        float3 p = from + direction * travelled;
        float4 clip = TransformWorldToHClip(p);
        if (clip.w <= 0) break;
        float2 uv = clip.xy / clip.w * 0.5 + 0.5;
#if UNITY_UV_STARTS_AT_TOP
        uv.y = 1 - uv.y;
#endif
        if (any(uv < 0) || any(uv > 1)) break;
        float behind = clip.w - LinearEyeDepth(SampleSceneDepth(uv), _ZBufferParams);
        if (behind > 0 && behind < stride * 2.5 + 1)
        {
            half2 edge = saturate(min(uv, 1 - uv) * 8);
            found = uv;
            share = edge.x * edge.y;
            break;
        }
        travelled += stride;
        stride *= REFLECTION_GROWTH;
    }
    return lerp(sky, SampleSceneColor(found), share);
}

half4 WaterFragment(WaterVaryings IN) : SV_Target
{
    float3 p = IN.positionWS;
    float3 toCamera = _WorldSpaceCameraPos - p;
    float away = length(toCamera);
    half3 view = toCamera / away;
    float2 screen = GetNormalizedScreenSpaceUV(IN.positionCS);
    float speed = length(IN.flow);

    // Wind moves the water where no river does.
    float2 wind = float2(0.35, 0.16);
    half3 wide = Carried(p.xz, IN.flow * 0.8 + wind, 19, 9);
    half3 near = Carried(p.xz + 31, IN.flow + wind * 0.7, 5.3, 3.5);
    half2 slope = wide.xy * 0.55 + near.xy * 0.6;
#ifdef _FINE_WATER
    slope += Carried(p.zx, IN.flow.yx * 1.1 + wind.yx, 1.7, 2).yx * 0.3 * saturate(1 - away / 60);
#endif
    half restless = _Roughness * lerp(0.55, 1.35, saturate(speed / 2));
    // From far away single waves blur into an even sheen.
    half calm = 1 / (1 + away * 0.004);
    half3 normal = normalize(half3(-slope.x * restless * calm, 1, -slope.y * restless * calm));

    // What lies below, straight through, and bent by the waves where that shows something under water.
    float3 bed = ScenePosition(screen);
    float depth = max(p.y - bed.y, 0);
    float2 bent = screen + normal.xz * _Refraction * saturate(depth) / (1 + away * 0.02);
    float3 bentBed = ScenePosition(bent);
    if (bentBed.y < p.y && distance(bentBed, _WorldSpaceCameraPos) > away)
    {
        screen = bent;
        bed = bentBed;
    }
    float through = min(distance(p, bed), 60);
    float below = max(p.y - bed.y, 0);

    float4 shadowCoord = TransformWorldToShadowCoord(p);
    Light light = GetMainLight(shadowCoord);
    half exposure = GetPreExposureMultiplier();
    half3 sun = light.color * light.shadowAttenuation * exposure;
    half3 ambient = SampleSH(half3(0, 1, 0)) * exposure;

    // Light is lost on the way down and again on the way up.
    half3 clear = exp(-_Absorb.rgb * (through + below * 0.5));
    half3 murk = _Murk.rgb * (sun * saturate(light.direction.y) + ambient) * 2;
    half3 colour = lerp(murk, SampleSceneColor(screen), clear);

    half facing = saturate(dot(normal, view));
    half fresnel = 0.02 + 0.98 * pow(1 - facing, 5);
    half3 bounce = reflect(-view, normal);
    bounce.y = abs(bounce.y);
    half3 mirrored = Mirrored(p, bounce, InterleavedGradientNoise(IN.positionCS.xy, 0) * 0.6);
    colour = lerp(colour, mirrored, fresnel);

    // The sun's glitter, wider where far waves are averaged.
    half3 halfway = normalize(light.direction + view);
    half rough = lerp(0.05, 0.16, saturate(away / 400));
    half spread = saturate(dot(normal, halfway));
    half a2 = rough * rough * rough * rough;
    half lobe = spread * spread * (a2 - 1) + 1.0001;
    half glitter = min(a2 / (PI * lobe * lobe), 60) * (0.02 + 0.98 * pow(1 - saturate(dot(halfway, view)), 5));
    colour += sun * glitter * 0.25 * saturate(light.direction.y * 8);

    // Foam laps at the banks and breaks where rivers run fast.
    half bubbles = near.z * 0.65 + wide.z * 0.6;
    half lap = 0.5 + 0.5 * sin(_Time.y * 0.9 + (wide.x + wide.y) * 5 + dot(p.xz, float2(0.11, 0.07)));
    half bank = saturate(1 - depth / lerp(0.16, 0.42, lap));
    half rapids = smoothstep(1.3, 2.6, speed) * 0.75;
    half foam = smoothstep(0.35, 0.75, bubbles * (0.55 + bank * 0.75 + rapids * 0.45)) * saturate(bank + rapids);
    // It gathers in some places and leaves others bare.
    foam *= _Foam * smoothstep(-0.45, 0.35, wide.x + near.y * 0.5) / (1 + away * 0.014);
    colour = lerp(colour, 0.75 * (sun * saturate(light.direction.y + 0.2) / PI * 2 + ambient), foam);

    // No hard line where the water ends.
    colour = lerp(SampleSceneColor(GetNormalizedScreenSpaceUV(IN.positionCS)), colour, saturate(depth * 14));
    colour = BlendDistanceFog(colour, IN.positionCS);
    return half4(ClampExposed(colour), 1);
}

#endif
