// Rivers and lakes. The mesh carries the water's speed, east and north, in its first texture coordinate.
Shader "Srishti/Water"
{
    Properties
    {
        [NoScaleOffset] _Waves ("Slope east, slope north, foam", 2D) = "grey" {}
        _Absorb ("Absorbed per metre", Color) = (0.55, 0.33, 0.43, 1)
        _Murk ("Colour of deep water", Color) = (0.016, 0.04, 0.034, 1)
        _Roughness ("Wave height", Range(0, 1)) = 0.28
        _Refraction ("Refraction", Range(0, 0.2)) = 0.06
        _Foam ("Foam", Range(0, 1)) = 0.7
    }

    SubShader
    {
        // Before other see-through things, such as the selection ring.
        Tags { "Queue" = "Transparent-100" "RenderType" = "Transparent" "RenderPipeline" = "UniversalPipeline" "IgnoreProjector" = "True" }

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            ZWrite Off
            HLSLPROGRAM
            #pragma target 4.5
            #pragma vertex WaterVertex
            #pragma fragment WaterFragment

            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT _SHADOWS_SOFT_LOW _SHADOWS_SOFT_MEDIUM _SHADOWS_SOFT_HIGH
            #pragma multi_compile _ _EXPOSURE
            // High quality: more waves and finer reflections. Set by LandscapeView.
            #pragma multi_compile_fragment _ _FINE_WATER
            #include_with_pragmas "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Fog.hlsl"

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DistanceFog.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareDepthTexture.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareOpaqueTexture.hlsl"
            #include "Water.hlsl"
            ENDHLSL
        }
    }
}
