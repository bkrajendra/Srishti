using Srishti.Core.View;
using Srishti.Runtime.Net;
using UnityEngine;
using UnityEngine.Rendering.Universal;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Lighter graphics in a browser: shorter and coarser shadows, no ambient occlusion, and a resolution
    /// that follows what the graphics hardware manages (<see cref="Sharpness"/>). Does not exist elsewhere.
    /// </summary>
    sealed class WebGraphics : MonoBehaviour
    {
        /// <summary>While the world loads, frames are slow for another reason than drawing.</summary>
        internal static bool IsLoading;

        readonly Sharpness _sharp = new();
        UniversalRenderPipelineAsset _pipeline;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        static void Begin()
        {
            if (!WebPage.IsOne) return;
            var go = new GameObject("Web graphics", typeof(WebGraphics));
            DontDestroyOnLoad(go);
        }

        void Start()
        {
            _pipeline = UniversalRenderPipeline.asset;
            _pipeline.shadowDistance = 90;
            _pipeline.shadowCascadeCount = 2;
            _pipeline.mainLightShadowmapResolution = 1024;
            foreach (var renderer in _pipeline.rendererDataList)
                foreach (var feature in renderer.rendererFeatures)
                    if (feature is ScreenSpaceAmbientOcclusion) feature.SetActive(false);
        }

        void Update()
        {
            if (!IsLoading && _sharp.Drew(Time.unscaledDeltaTime)) _pipeline.renderScale = _sharp.Share;
        }
    }
}
