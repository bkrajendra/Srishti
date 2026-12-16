// Loose stones, boulders, outcrops and cliffs. StoneView says which lie where.
Shader "Srishti/Stone"
{
    Properties
    {
        [NoScaleOffset] _GroundColour ("Ground colour", 2DArray) = "" {}
        [NoScaleOffset] _GroundSurface ("Normal X, normal Y, height", 2DArray) = "" {}
        _Tone ("Tone", Color) = (1, 1, 1, 1)
        _Gloss ("Smoothness", Range(0, 1)) = 0.14
        _Moss ("Moss", Range(0, 1)) = 0.5
        _Scale ("Texture repeats, against the land's", Float) = 1
    }

    SubShader
    {
        Tags { "Queue" = "AlphaTest" "RenderType" = "TransparentCutout" "RenderPipeline" = "UniversalPipeline" "IgnoreProjector" = "True" }

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex StoneVertex
            #pragma fragment StoneColour
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH
            #pragma multi_compile_fragment _ _CLUSTER_LIGHT_LOOP
            #pragma multi_compile_fragment _ _SCREEN_SPACE_OCCLUSION
            #pragma multi_compile _ _EXPOSURE
            #include_with_pragmas "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Fog.hlsl"
            #include "Stone.hlsl"
            ENDHLSL
        }

        Pass
        {
            Name "DepthNormals"
            Tags { "LightMode" = "DepthNormals" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex StoneVertex
            #pragma fragment StoneDepth
            #include "Stone.hlsl"
            ENDHLSL
        }

        Pass
        {
            Name "ShadowCaster"
            Tags { "LightMode" = "ShadowCaster" }
            ColorMask 0
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex StoneVertex
            #pragma fragment StoneShadow
            #define SHADOW_PASS
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Shadows.hlsl"
            #include "Stone.hlsl"
            ENDHLSL
        }
    }
}
