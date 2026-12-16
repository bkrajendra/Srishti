#ifndef SRISHTI_GROUND_INCLUDED
#define SRISHTI_GROUND_INCLUDED

#include "GroundTexture.hlsl"
#include "Haze.hlsl"

TEXTURE2D(_CoverA);
TEXTURE2D(_CoverB);
SAMPLER(sampler_CoverA);
float4 _CoverA_TexelSize;
half _Macro;

void GroundFragment(Varyings IN, out half4 outColor : SV_Target0)
{
    float3 p = IN.positionWS;
    half3 up = normalize(IN.normal.xyz);
    float2 coverUV = (IN.uvMainAndLM.xy * (_CoverA_TexelSize.zw - 1) + 0.5) * _CoverA_TexelSize.xy;
    half4 coverA = SAMPLE_TEXTURE2D(_CoverA, sampler_CoverA, coverUV);
    half4 coverB = SAMPLE_TEXTURE2D(_CoverB, sampler_CoverA, coverUV);
    half cover[LAYERS] = { coverA.r, coverA.g, coverA.b, coverA.a, coverB.r, coverB.g, coverB.b, coverB.a };

    half bare = _TroddenScale.x > 0 ? BareAt(p.xz, SAMPLE_TEXTURE2D(_Trodden, sampler_Trodden, TroddenUV(p.xz)).r) : 0;
    cover[EARTH] += bare * (cover[GRASS] + cover[FOREST]);
    cover[GRASS] *= 1 - bare;
    cover[FOREST] *= 1 - bare;

    float3 px = ddx(p), py = ddy(p);
    half farShare = smoothstep(FAR_FROM, FAR_FULL, distance(p, _WorldSpaceCameraPos));
    // Cliffs are seen from the side.
    half2 side = abs(up.xz);
    side = pow(side, 4);
    side /= max(side.x + side.y, 1e-4);

    half3 colours[LAYERS];
    half3 normals[LAYERS];
    half strength[LAYERS];
    half highest = 0;
    uint i;
    [unroll] for (i = 0; i < LAYERS; i++)
    {
        colours[i] = 0;
        normals[i] = up;
        strength[i] = 0;
        [branch] if (cover[i] > 0.01)
        {
            float scale = 1 / TileMetres[i];
            Ground g;
            if (i == CLIFF)
            {
                Ground x = (Ground)0, z = (Ground)0;
                [branch] if (side.x > 0.03) x = SampleScaled(p.zy * scale, px.zy * scale, py.zy * scale, i, farShare);
                [branch] if (side.y > 0.03) z = SampleScaled(p.xy * scale, px.xy * scale, py.xy * scale, i, farShare);
                half share = side.y <= 0.03 ? 0 : side.x <= 0.03 ? 1 : side.y;
                g = Mix(x, z, share);
                normals[i] = up + half3(0, x.bump.y, x.bump.x) * ((1 - share) * Bumpiness[i]) + half3(z.bump.x, z.bump.y, 0) * (share * Bumpiness[i]);
            }
            else
            {
                g = SampleScaled(p.xz * scale, px.xz * scale, py.xz * scale, i, farShare);
                normals[i] = up + half3(g.bump.x, 0, g.bump.y) * Bumpiness[i];
            }
            colours[i] = g.colour * Tint[i];
            // Trodden soil is darker and duller than a clay bed.
            if (i == EARTH) colours[i] *= lerp(half3(1, 1, 1), half3(0.74, 0.98, 0.95), bare);
            if (i == CLIFF) colours[i] *= StoneTone(p);
            // Stones stick out of the sand that covers them, rather than fading into it.
            strength[i] = cover[i] * (0.35 + g.height);
            highest = max(highest, strength[i]);
        }
    }

    half3 albedo = 0, normal = 0;
    half smoothness = 0, total = 0;
    half depth = 0.22 * highest + 0.01;
    [unroll] for (i = 0; i < LAYERS; i++)
    {
        half w = max(strength[i] - highest + depth, 0) * step(0.01, cover[i]);
        albedo += colours[i] * w;
        normal += normals[i] * w;
        smoothness += Smoothness[i] * w;
        total += w;
    }
    albedo /= total;
    smoothness /= total;

    albedo *= GroundTone(p.xz, cover[0] + cover[1] * 0.5, _Macro);

    InputData inputData;
    InitializeInputData(IN, half3(0, 0, 1), inputData);
    inputData.normalWS = normalize(normal);
    InitializeBakedGIData(IN, inputData);
    URP_LIGHT_ACCUM4 color = UniversalFragmentPBR(inputData, albedo, 0, half3(0, 0, 0), smoothness, 1, half3(0, 0, 0), 1);
    half exposure = inputData.preExposureMultiplier;
    outColor = half4(ClampExposed(Hazed(color.rgb * exposure, p, exposure)), 1);
}

#endif
