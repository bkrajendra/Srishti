// The land around the map: the ground's own grass and rock, and darker patches for woods.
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
        };

        HorizonOut HorizonVertex(float3 position : POSITION, float3 normal : NORMAL)
        {
            HorizonOut o;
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
            half crowns = ValueNoise(p.xz / 7) * 0.6 + ValueNoise(p.xz / 3) * 0.4;
            albedo = lerp(albedo, half3(0.028, 0.05, 0.014) * (0.5 + crowns), woods);
            half bare = smoothstep(0.82, 0.68, normal.y + (patch - 0.5) * 0.3);
            uv = p.xz / TileMetres[CLIFF];
            albedo = lerp(albedo, SampleScaled(uv, ddx(uv), ddy(uv), CLIFF, farShare).colour * Tint[CLIFF] * StoneTone(p), bare);
            albedo = lerp(albedo, half3(0.62, 0.66, 0.72), smoothstep(250, 420, p.y + (patch - 0.5) * 190) * smoothstep(0.5, 0.8, normal.y));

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
