using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>Sun, moon and sky from the host's clock, never from this computer's.</summary>
    public sealed class SkyView : MonoBehaviour
    {
        [SerializeField] WorldClient client;
        [SerializeField] Light sun;
        [SerializeField] Light moon;
        [SerializeField] Material skybox;

        [SerializeField] float sunIntensity = 1.6f;
        [SerializeField] float moonIntensity = 0.3f;

        static readonly int Exposure = Shader.PropertyToID("_Exposure");

        readonly SkyClock _clock = new();
        Material _sky;

        /// <summary>Minute of the world's day that is drawn now.</summary>
        public double MinuteOfDay => _clock.MinuteOfDay;
        /// <summary>Day of the world's year that is drawn now; 0 is the first day of spring.</summary>
        public double DayOfYear => _clock.DayOfYear;

        void Awake()
        {
            _sky = new Material(skybox);
            RenderSettings.skybox = _sky;
            RenderSettings.ambientMode = AmbientMode.Trilight;
        }

        void OnEnable()
        {
            client.Store.SnapshotApplied += Follow;
            client.Store.FrameApplied += OnFrame;
        }

        void OnDisable()
        {
            client.Store.SnapshotApplied -= Follow;
            client.Store.FrameApplied -= OnFrame;
        }

        void OnDestroy() => Destroy(_sky);

        void OnFrame(FrameMessage frame, bool ticked) => Follow();

        void Follow() => _clock.Follow(client.Store.Tick, client.Store.Status.TicksPerDay);

        void Update()
        {
            // Morning light until a world arrives.
            if (!client.Store.HasWorld) Draw(540, 0);
            else
            {
                _clock.Advance(Time.unscaledDeltaTime);
                Draw(_clock.MinuteOfDay, _clock.DayOfYear);
            }
        }

        void Draw(double minute, double day)
        {
            var toSun = SunPath.SunDirection(minute, day);
            var toMoon = SunPath.MoonDirection(minute, day);
            var daylight = SunPath.Daylight(toSun);

            // Only the one that is up shines, so the pipeline's main light and its shadows follow it.
            Shine(sun, toSun, sunIntensity);
            Shine(moon, toMoon, moonIntensity);
            sun.color = Color.Lerp(new Color(1, 0.55f, 0.3f), new Color(1, 0.96f, 0.9f), Mathf.Clamp01(toSun.Y / 0.4f));
            RenderSettings.sun = sun.enabled ? sun : moon;

            _sky.SetFloat(Exposure, Mathf.Lerp(0.04f, 1.2f, daylight));
            RenderSettings.ambientSkyColor = Color.Lerp(new Color(0.16f, 0.2f, 0.3f), new Color(0.46f, 0.55f, 0.66f), daylight);
            RenderSettings.ambientEquatorColor = Color.Lerp(new Color(0.12f, 0.14f, 0.2f), new Color(0.38f, 0.41f, 0.42f), daylight);
            RenderSettings.ambientGroundColor = Color.Lerp(new Color(0.05f, 0.055f, 0.07f), new Color(0.2f, 0.19f, 0.15f), daylight);
            RenderSettings.reflectionIntensity = Mathf.Lerp(0.09f, 1, daylight);
        }

        static void Shine(Light light, System.Numerics.Vector3 towards, float intensity)
        {
            light.enabled = towards.Y > 0;
            light.intensity = intensity * Mathf.Clamp01(towards.Y / 0.15f);
            light.transform.rotation = Quaternion.LookRotation(new Vector3(-towards.X, -towards.Y, -towards.Z));
        }
    }
}
