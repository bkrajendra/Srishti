// Far trees and bushes: one picture each, taken from the nearest of 16 sides.
Shader "Srishti/PlantFar"
{
    Properties
    {
        [NoScaleOffset] _Far ("Colour and shape", 2D) = "white" {}
        [NoScaleOffset] _FarNormal ("Normal, share of leaves", 2D) = "grey" {}
    }

    SubShader
    {
        Tags { "Queue" = "AlphaTest" "RenderType" = "TransparentCutout" "RenderPipeline" = "UniversalPipeline" "IgnoreProjector" = "True" }
        Cull Off

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex FarVertex
            #pragma fragment FarColour
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH
            #pragma multi_compile_fragment _ _SCREEN_SPACE_OCCLUSION
            #pragma multi_compile _ _EXPOSURE
            #include "PlantFar.hlsl"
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
            #pragma vertex FarVertex
            #pragma fragment FarDepth
            #include "PlantFar.hlsl"
            ENDHLSL
        }

        Pass
        {
            Name "DepthNormals"
            Tags { "LightMode" = "DepthNormals" }
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex FarVertex
            #pragma fragment FarDepth
            #include "PlantFar.hlsl"
            ENDHLSL
        }
    }
}
