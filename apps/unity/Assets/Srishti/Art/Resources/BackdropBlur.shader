// Blurs a small copy of the finished picture for the glass panels to show behind them, as the web's
// backdrop-filter: blur(20px) saturate(160%) does. Loaded from Resources by Runtime/Hud/Backdrop.cs.
Shader "Hidden/Srishti/BackdropBlur"
{
    SubShader
    {
        Tags { "RenderPipeline" = "UniversalPipeline" }
        ZWrite Off ZTest Always Cull Off Blend Off

        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
        #include "Packages/com.unity.render-pipelines.core/Runtime/Utilities/Blit.hlsl"

        // Texels between the taps of one blur pass; two passes each way make a soft, wide blur.
        #define SPREAD 1.8

        // Set by Backdrop.cs: one texel of the full picture, and of the small copy.
        float4 _FullTexel;
        float4 _SmallTexel;

        half3 Tap(float2 uv)
        {
            return SAMPLE_TEXTURE2D_X(_BlitTexture, sampler_LinearClamp, uv).rgb;
        }

        // Nine taps of a Gaussian read as five, by letting the bilinear filter weigh pairs.
        half4 Blur(float2 uv, float2 step)
        {
            half3 c = Tap(uv) * 0.2270270270;
            c += (Tap(uv + step * 1.3846153846) + Tap(uv - step * 1.3846153846)) * 0.3162162162;
            c += (Tap(uv + step * 3.2307692308) + Tap(uv - step * 3.2307692308)) * 0.0702702703;
            return half4(c, 1);
        }
        ENDHLSL

        Pass
        {
            Name "Shrink"
            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Shrink
            // Four bilinear taps cover the four by four pixels under each texel, so nothing flickers.
            half4 Shrink(Varyings i) : SV_Target
            {
                float2 t = _FullTexel.xy;
                half3 c = (Tap(i.texcoord + t * float2(-1, -1)) + Tap(i.texcoord + t * float2(1, -1))
                    + Tap(i.texcoord + t * float2(-1, 1)) + Tap(i.texcoord + t * float2(1, 1))) * 0.25;
                half grey = dot(c, half3(0.2126, 0.7152, 0.0722));
                return half4(max(lerp(grey.xxx, c, 1.6), 0), 1);
            }
            ENDHLSL
        }

        Pass
        {
            Name "Across"
            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Across
            half4 Across(Varyings i) : SV_Target { return Blur(i.texcoord, float2(_SmallTexel.x * SPREAD, 0)); }
            ENDHLSL
        }

        Pass
        {
            Name "Down"
            HLSLPROGRAM
            #pragma vertex Vert
            #pragma fragment Down
            half4 Down(Varyings i) : SV_Target { return Blur(i.texcoord, float2(0, _SmallTexel.y * SPREAD)); }
            ENDHLSL
        }
    }
}
