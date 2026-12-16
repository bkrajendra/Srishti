// The sky from SkyView's colours: sun, moon, stars and drifting clouds.
Shader "Srishti/Sky"
{
    Properties
    {
        _Clouds ("Cloud cover", Range(0, 1)) = 0.45
    }

    SubShader
    {
        Tags { "Queue" = "Background" "RenderType" = "Background" "PreviewType" = "Skybox" "RenderPipeline" = "UniversalPipeline" }
        Cull Off
        ZWrite Off

        Pass
        {
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex SkyVertex
            #pragma fragment SkyFragment
            #pragma multi_compile _ _EXPOSURE
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareExposureTexture.hlsl"
            #include "Meadow.hlsl"
            #include "Haze.hlsl"

            half _Clouds;
            /// Cosine and sine of how far the stars have turned; brightness of the stars; brightness of the sun's disc.
            float4 _SkyStars;
            float4 _SkySunLight;

            struct SkyOut
            {
                float4 clip : SV_POSITION;
                float3 way : TEXCOORD0;
            };

            SkyOut SkyVertex(float3 position : POSITION)
            {
                SkyOut o;
                o.way = position;
                o.clip = TransformObjectToHClip(position);
                return o;
            }

            float Fractal(float2 p, int octaves)
            {
                float sum = 0, strength = 0.5;
                for (int i = 0; i < octaves; i++)
                {
                    sum += ValueNoise(p) * strength;
                    p = float2(p.x * 1.62 - p.y * 1.18, p.x * 1.18 + p.y * 1.62) + 7.3;
                    strength *= 0.5;
                }
                return sum;
            }

            half3 Stars(float3 way)
            {
                way = float3(way.x * _SkyStars.x - way.y * _SkyStars.y, way.x * _SkyStars.y + way.y * _SkyStars.x, way.z);
                float3 side = abs(way);
                float2 uv = side.x > side.y && side.x > side.z ? way.yz / way.x + 10 * sign(way.x)
                    : side.y > side.z ? way.xz / way.y + 20 * sign(way.y) + 5 : way.xy / way.z + 30 * sign(way.z) + 9;
                uv *= 85;
                float2 cell = floor(uv);
                float own = Hash(cell);
                float2 at = float2(Hash(cell + 31.7), Hash(cell + 77.1)) * 0.7 + 0.15;
                // As wide as a screen dot at least, so that stars don't flicker when the camera turns.
                float wide = max(length(fwidth(uv)), 0.05);
                float2 off = (uv - cell - at) / min(wide, 0.5);
                float bright = pow(saturate((own - 0.86) / 0.14), 5) * 1.1 + 0.025 * step(0.8, own);
                half3 hue = lerp(half3(1, 0.82, 0.66), half3(0.75, 0.85, 1), Hash(cell + 5.5));
                return hue * bright * exp(-dot(off, off) * 2.6);
            }

            half4 SkyFragment(SkyOut o) : SV_Target
            {
                float3 way = normalize(o.way);
                half3 sky = ClearSky(way);
                half above = smoothstep(-0.01, 0.06, way.y);

                half3 lights = Stars(way) * _SkyStars.z * smoothstep(0, 0.35, way.y);
                // Both discs are drawn larger than they are, as people remember them.
                float toSun = dot(way, _SkySun.xyz);
                lights += _SkySunLight.rgb * 22 * smoothstep(0.99985, 0.99992, toSun);
                float3 moon = _SkyMoon.xyz;
                float toMoon = dot(way, moon);
                [branch] if (toMoon > 0.9995)
                {
                    float3 right = normalize(cross(float3(0, 1, 0.01), moon)), up = cross(moon, right);
                    float2 face = float2(dot(way, right), dot(way, up)) / 0.0165;
                    half seas = smoothstep(0.42, 0.62, Fractal(face * 1.5 + 4.2, 4));
                    half disc = smoothstep(1, 0.94, length(face));
                    lights = lerp(lights, _SkyMoonLight.rgb * half3(4.6, 4.1, 3.4) * lerp(1, 0.5, seas), disc);
                }

                [branch] if (way.y > 0.015)
                {
                    // A flat layer of cloud, seen from below; it bends down with the earth.
                    float2 at = way.xz / (way.y + 0.12) * 1.9 + _Time.y * float2(0.0035, 0.0016);
                    float thick = Fractal(at + 2.3 * Fractal(at * 0.35 + 3, 2), 5);
                    half edge = 0.72 - 0.42 * _Clouds;
                    half cover = smoothstep(edge, edge + 0.2, thick) * smoothstep(0.015, 0.16, way.y);
                    // Thinner towards the light means a bright edge.
                    float2 towards = (_SkySun.y > 0 ? _SkySun.xz : _SkyMoon.xz) * 0.16;
                    half deeper = Fractal(at + towards + 2.3 * Fractal(at * 0.35 + 3, 2), 3) - thick + 0.06;
                    half bright = saturate(0.72 - deeper * 2.2 - (thick - edge) * 0.55);
                    half3 light = _SkySunLight.rgb * 0.62 + _SkyMoonLight.rgb * 0.3;
                    half3 cloud = lerp(_SkyHorizon.rgb * 0.55 + _SkyZenith.rgb * 0.35, light + _SkyHorizon.rgb * 0.45, bright);
                    cloud += _SkyGlow.rgb * 0.5 * pow(saturate(toSun), 6);
                    // Far clouds sink into the haze.
                    cloud = lerp(sky, cloud, smoothstep(0, 0.3, way.y));
                    sky = lerp(sky, cloud, cover * 0.92);
                    lights *= 1 - cover * 0.97;
                }
                sky += lights * above;
                return half4(sky * GetPreExposureMultiplier(), 1);
            }
            ENDHLSL
        }
    }
}
