// Trees, bushes and ferns near the camera. VegetationView says which stand where.
Shader "Srishti/Plant"
{
    Properties
    {
        [NoScaleOffset] _Picture ("Colour; shape of leaves, or height of bark", 2D) = "white" {}
        [NoScaleOffset] _Surface ("Slopes, light let through", 2D) = "bump" {}
        [Toggle(_LEAVES)] _Leaves ("Leaves", Float) = 0
        [Enum(Off, 0, Back, 2)] _Sides ("Hidden side", Float) = 2
    }

    SubShader
    {
        Tags { "Queue" = "AlphaTest" "RenderType" = "TransparentCutout" "RenderPipeline" = "UniversalPipeline" "IgnoreProjector" = "True" }
        Cull [_Sides]

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex PlantVertex
            #pragma fragment PlantColour
            #pragma shader_feature_local _LEAVES
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH
            #pragma multi_compile_fragment _ _SCREEN_SPACE_OCCLUSION
            #pragma multi_compile _ _EXPOSURE
            #include "PlantNear.hlsl"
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
            #pragma vertex PlantVertex
            #pragma fragment PlantDepth
            #pragma shader_feature_local _LEAVES
            #include "PlantNear.hlsl"
            ENDHLSL
        }

        Pass
        {
            Name "DepthNormals"
            Tags { "LightMode" = "DepthNormals" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex PlantVertex
            #pragma fragment PlantDepth
            #pragma shader_feature_local _LEAVES
            #include "PlantNear.hlsl"
            ENDHLSL
        }

        Pass
        {
            Name "ShadowCaster"
            Tags { "LightMode" = "ShadowCaster" }
            ColorMask 0
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex PlantVertex
            #pragma fragment PlantShadow
            #pragma shader_feature_local _LEAVES
            #define SHADOW_PASS
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Shadows.hlsl"
            #include "PlantNear.hlsl"
            ENDHLSL
        }
    }
}
