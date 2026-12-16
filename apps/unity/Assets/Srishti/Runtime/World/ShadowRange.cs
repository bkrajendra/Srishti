using Srishti.Core.Landscape;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Spends the shadow maps on what is in view: near the ground on the trees around the camera, high up
    /// on the mountains below.
    /// </summary>
    public sealed class ShadowRange : MonoBehaviour
    {
        /// <summary>Shadows reach this many times the camera's height, up to the limit in metres.</summary>
        const float PerMetreUp = 5, Farthest = 2600;

        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;

        UniversalRenderPipelineAsset _pipeline;
        float _usual;

        /// <summary>How far plants and stones throw shadows. From high up theirs are too small to see.</summary>
        public float ForSmallThings
        {
            get
            {
                FollowQuality();
                return _usual;
            }
        }

        /// <summary>How far shadows reach now.</summary>
        public float Now => _pipeline != null ? _pipeline.shadowDistance : 0;

        void OnDisable() => Restore();

        void FollowQuality()
        {
            var pipeline = GraphicsSettings.currentRenderPipeline as UniversalRenderPipelineAsset;
            if (pipeline != _pipeline)
            {
                Restore();
                _pipeline = pipeline;
                _usual = pipeline != null ? pipeline.shadowDistance : 0;
            }
        }

        void LateUpdate()
        {
            FollowQuality();
            if (_pipeline == null || landscape.Heights == null) return;
            var at = view.transform.position;
            var reach = Mathf.Clamp((at.y - landscape.SurfaceAt(at.x, at.z)) * PerMetreUp, _usual, Farthest);
            // In steps, so that shadow edges don't crawl on every move.
            reach = _usual * Mathf.Pow(1.25f, Mathf.Round(Mathf.Log(reach / _usual, 1.25f)));
            if (!Mathf.Approximately(_pipeline.shadowDistance, reach)) _pipeline.shadowDistance = reach;
        }

        // The setting lives in a project asset, which must not keep what was set in Play Mode.
        void Restore()
        {
            if (_pipeline != null) _pipeline.shadowDistance = _usual;
            _pipeline = null;
        }
    }
}
