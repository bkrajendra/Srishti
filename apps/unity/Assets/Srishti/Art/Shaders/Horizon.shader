// The land around the map: the ground's own grass and rock, and darker patches for woods. UV x is the
// share of rock carried on from the map's rocky edge tiles, so edge mountains don't turn green at the edge.
Shader "Srishti/Horizon"
{
    Properties
    {
        [NoScaleOffset] _GroundColour ("Colour", 2DArray) = "" {}
        [NoScaleOffset] _GroundSurface ("Normal X, normal Y, height", 2DArray) = "" {}
        _Macro ("Large-scale variation", Range(0, 1)) = 0.5
        _Fade ("Distance at which the air hides it", Float) = 6500
    }

    SubShader
    {
        Tags { "Queue" = "Geometry" "RenderType" = "Opaque" "RenderPipeline" = "UniversalPipeline" "IgnoreProjector" = "True" }

        HLSLINCLUDE
        #include "Plant.hlsl"
        #include "GroundTexture.hlsl"

        half _Macro;
        float _Fade;

        struct HorizonOut
        {
            float4 clip : SV_POSITION;
            float3 world : TEXCOORD0;
            half3 normal : TEXCOORD1;
            half rock : TEXCOORD2;
        };

        HorizonOut HorizonVertex(float3 position : POSITION, float3 normal : NORMAL, float2 uv : TEXCOORD0)
        {
            HorizonOut o;
            o.rock = uv.x;
            o.world = TransformObjectToWorld(position);
            o.clip = TransformWorldToHClip(o.world);
            o.normal = normal;
            return o;
        }

        half4 HorizonDepth(HorizonOut o) : SV_Target
        {
            return half4(PackNormalWSToTexture(normalize(o.normal)), 0);
        }

        half4 HorizonColour(HorizonOut o) : SV_Target
        {
            float3 p = o.world;
            half3 normal = normalize(o.normal);
            float2 uv = p.xz / TileMetres[0];
            half farShare = smoothstep(FAR_FROM, FAR_FULL, distance(p, _WorldSpaceCameraPos));
            half3 albedo = SampleScaled(uv, ddx(uv), ddy(uv), 0, farShare).colour * Tint[0] * GroundTone(p.xz, 1, _Macro);
            float patch = ValueNoise(p.xz / 260 + 3) * 0.6 + ValueNoise(p.xz / 90) * 0.28 + ValueNoise(p.xz / 24) * 0.12;
            half woods = smoothstep(0.54, 0.6, patch) * smoothstep(0.62, 0.8, normal.y);
            woods *= 1 - saturate(o.rock * 1.5);
            half crowns = ValueNoise(p.xz / 7) * 0.6 + ValueNoise(p.xz / 3) * 0.4;
            albedo = lerp(albedo, half3(0.028, 0.05, 0.014) * (0.5 + crowns), woods);
            half bare = smoothstep(0.82, 0.68, normal.y + (patch - 0.5) * 0.3) * (1 - saturate(o.rock * 1.5));
            uv = p.xz / TileMetres[CLIFF];
            albedo = lerp(albedo, SampleScaled(uv, ddx(uv), ddy(uv), CLIFF, farShare).colour * Tint[CLIFF] * StoneTone(p), bare);
            // The map's mountains are covered in loose stones, so the rock carried on from them is too.
            half stony = saturate(o.rock * 1.2 - (patch - 0.5) * 0.4 * (1 - o.rock));
            half3 snow = half3(0.62, 0.66, 0.72);
            [branch] if (o.rock > 0.01)
            {
                uv = p.xz / TileMetres[SCREE];
                albedo = lerp(albedo, SampleScaled(uv, ddx(uv), ddy(uv), SCREE, farShare).colour * Tint[SCREE] * GroundTone(p.xz, 0, _Macro), stony);
                uv = p.xz / TileMetres[SNOW];
                snow = lerp(snow, SampleScaled(uv, ddx(uv), ddy(uv), SNOW, farShare).colour * Tint[SNOW], saturate(o.rock * 2));
            }
            // On rock carried on from the map the snow starts where it does on the map's mountains (240 m).
            float snowFrom = lerp(250, 228, o.rock), snowFull = lerp(420, 254, o.rock);
            half wander = (patch - 0.5) * lerp(190, 24, o.rock);
            albedo = lerp(albedo, snow, smoothstep(snowFrom, snowFull, p.y + wander) * smoothstep(0.5, 0.8, normal.y));

            Light light = GetMainLight();
            half3 lit = albedo * (light.color * saturate(dot(normal, light.direction)) + AmbientFrom(normal));
            half exposure = GetPreExposureMultiplier();
            lit = Hazed(lit * exposure, p, exposure);
            // Its own end never shows.
            float3 way = normalize(p - _WorldSpaceCameraPos);
            half3 air = _SkyHorizon.rgb + SunGlow(half3(way.x, 0, way.z), 0.6);
            lit = lerp(lit, air * exposure, smoothstep(0.35, 1, distance(p.xz, _WorldSpaceCameraPos.xz) / _Fade));
            return half4(ClampExposed(lit), 1);
        }
        ENDHLSL

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex HorizonVertex
            #pragma fragment HorizonColour
            #pragma multi_compile _ _EXPOSURE
            ENDHLSL
        }

        // Without ambient occlusion URP fills in the depth with this pass, and draws nothing that lacks it.
        Pass
        {
            Name "DepthOnly"
            Tags { "LightMode" = "DepthOnly" }
            ColorMask R
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex HorizonVertex
            #pragma fragment HorizonDepth
            ENDHLSL
        }

        Pass
        {
            Name "DepthNormals"
            Tags { "LightMode" = "DepthNormals" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex HorizonVertex
            #pragma fragment HorizonDepth
            ENDHLSL
        }
    }
}
