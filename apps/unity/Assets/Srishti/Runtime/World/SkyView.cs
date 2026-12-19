using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Sun, moon, sky, haze and how far the eye opens, from the host's clock, never from this computer's.
    /// The colours come from <see cref="SkyLook"/>; the shaders in Haze.hlsl and Sky.shader draw them.
    /// </summary>
    public sealed class SkyView : MonoBehaviour
    {
        /// <summary>Heights over which the haze and the morning mist thin out, in metres.</summary>
        const float HazeHeight = 900, MistHeight = 28;
        /// <summary>How far eyes open in a deep wood, in stops, and how long they take.</summary>
        const float ShadeStops = 1.7f, AdaptSeconds = 0.8f;
        /// <summary>The reflected sky is drawn again when the sun has moved this far, or after this many seconds.</summary>
        const float ReflectDegrees = 0.4f, ReflectSeconds = 15;

        static readonly int Zenith = Shader.PropertyToID("_SkyZenith");
        static readonly int Horizon = Shader.PropertyToID("_SkyHorizon");
        static readonly int Glow = Shader.PropertyToID("_SkyGlow");
        static readonly int ToSun = Shader.PropertyToID("_SkySun");
        static readonly int ToMoon = Shader.PropertyToID("_SkyMoon");
        static readonly int SunLight = Shader.PropertyToID("_SkySunLight");
        static readonly int MoonLight = Shader.PropertyToID("_SkyMoonLight");
        static readonly int Stars = Shader.PropertyToID("_SkyStars");
        static readonly int Air = Shader.PropertyToID("_Air");
        static readonly int AirFloor = Shader.PropertyToID("_AirFloor");

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;
        [SerializeField] Light sun;
        [SerializeField] Light moon;
        [SerializeField] Material skybox;

        readonly SkyClock _clock = new();
        VolumeProfile _eyeSettings;
        ColorAdjustments _eye;
        ReflectionProbe _probe;
        Vector3 _reflected;
        float _reflectAt;
        int _rendering = -1;
        float _shade;

        /// <summary>Minute of the world's day that is drawn now.</summary>
        public double MinuteOfDay => _clock.MinuteOfDay;
        /// <summary>Day of the world's year that is drawn now; 0 is the first day of spring.</summary>
        public double DayOfYear => _clock.DayOfYear;

        void Awake()
        {
            RenderSettings.skybox = skybox;
            RenderSettings.ambientMode = AmbientMode.Trilight;
            // Over the project's own settings, which stay as they are.
            _eyeSettings = ScriptableObject.CreateInstance<VolumeProfile>();
            _eye = _eyeSettings.Add<ColorAdjustments>();
            _eye.postExposure.overrideState = _eye.saturation.overrideState = _eye.colorFilter.overrideState = true;
            var volume = gameObject.AddComponent<Volume>();
            volume.isGlobal = true;
            volume.priority = 1;
            volume.sharedProfile = _eyeSettings;

            // Sees only the sky. Its picture is the reflection for the whole scene, not for a place in it.
            _probe = new GameObject("Reflected Sky").AddComponent<ReflectionProbe>();
            _probe.transform.SetParent(transform, false);
            _probe.mode = ReflectionProbeMode.Realtime;
            _probe.refreshMode = ReflectionProbeRefreshMode.ViaScripting;
            _probe.timeSlicingMode = ReflectionProbeTimeSlicingMode.IndividualFaces;
            _probe.clearFlags = ReflectionProbeClearFlags.Skybox;
            _probe.cullingMask = 0;
            _probe.resolution = 128;
            _probe.hdr = true;
            _probe.size = Vector3.one * 0.01f;
            _probe.transform.position = new Vector3(0, -5000, 0);
            RenderSettings.defaultReflectionMode = DefaultReflectionMode.Custom;
            RenderSettings.reflectionIntensity = 1;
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

        void OnDestroy()
        {
            Destroy(_eye);
            Destroy(_eyeSettings);
        }

        void OnFrame(FrameMessage frame, bool ticked) => Follow();

        void Follow() => _clock.Follow(client.Store.Tick, client.Store.Status.TicksPerDay);

        // After the camera has moved.
        void LateUpdate()
        {
            // Morning light until a world arrives.
            if (!client.Store.HasWorld) Draw(540, 0);
            else
            {
                _clock.Advance(Time.unscaledDeltaTime);
                Draw(_clock.MinuteOfDay, _clock.DayOfYear);
            }
        }

        /// <summary>How many times brighter than it is everything is shown now, as an eye does in the dark. What is painted over the world is divided by it.</summary>
        public float Brightening { get; private set; } = 1;

        void Draw(double minute, double day)
        {
            var toSun = SunPath.SunDirection(minute, day);
            var toMoon = SunPath.MoonDirection(minute, day);
            var look = new SkyLook(toSun, toMoon, minute);

            // Only the one that is up shines, so the pipeline's main light and its shadows follow it.
            Shine(sun, toSun, look.Sun);
            Shine(moon, toMoon, look.Moon);
            RenderSettings.sun = sun.enabled ? sun : moon;

            RenderSettings.ambientSkyColor = Shown(look.FromSky);
            RenderSettings.ambientEquatorColor = Shown(look.FromSide);
            RenderSettings.ambientGroundColor = Shown(look.FromGround);
            // For what uses the pipeline's own shaders.
            RenderSettings.fogColor = Shown(look.Horizon);
            RenderSettings.fogDensity = look.Haze * 0.8f;

            Shader.SetGlobalVector(Zenith, Linear(look.Zenith));
            Shader.SetGlobalVector(Horizon, Linear(look.Horizon));
            Shader.SetGlobalVector(Glow, Linear(look.Glow));
            Shader.SetGlobalVector(ToSun, Linear(toSun));
            Shader.SetGlobalVector(ToMoon, Linear(toMoon));
            Shader.SetGlobalVector(SunLight, Linear(look.Sun));
            Shader.SetGlobalVector(MoonLight, Linear(look.Moon));
            var turned = (float)(minute / 1440 * 2 * Mathf.PI);
            Shader.SetGlobalVector(Stars, new Vector4(Mathf.Cos(turned), Mathf.Sin(turned), look.Stars, 0));
            Shader.SetGlobalVector(Air, new Vector4(look.Haze, 1 / HazeHeight, look.Mist, 1 / MistHeight));
            var heights = landscape.Heights;
            Shader.SetGlobalFloat(AirFloor, heights?.Lowest ?? 0);

            var shade = 0f;
            if (heights != null)
            {
                var at = view.transform.position;
                shade = Canopy.ShadeAt(landscape.Grid, TileSpace.ToTiles(at.x), TileSpace.ToTiles(at.z), at.y - landscape.SurfaceAt(at.x, at.z));
            }
            _shade += (shade - _shade) * (1 - Mathf.Exp(-Time.unscaledDeltaTime / AdaptSeconds));
            _eye.postExposure.value = look.Exposure + ShadeStops * _shade;
            Brightening = Mathf.Pow(2, _eye.postExposure.value);

            _eye.saturation.value = Mathf.Lerp(0, -45, look.Dimness);
            _eye.colorFilter.value = Color.Lerp(Color.white, new Color(0.86f, 0.94f, 1.1f), look.Dimness);

            Reflect(Linear(toSun));
        }

        void Reflect(Vector3 toSun)
        {
            // One picture takes several frames.
            if (_rendering >= 0 && !_probe.IsFinishedRendering(_rendering)) return;
            if (_rendering >= 0) RenderSettings.customReflectionTexture = _probe.texture;
            if (_rendering >= 0 && Time.unscaledTime < _reflectAt && Vector3.Angle(toSun, _reflected) < ReflectDegrees) return;
            _reflected = toSun;
            _reflectAt = Time.unscaledTime + ReflectSeconds;
            _rendering = _probe.RenderProbe();
        }

        static void Shine(Light light, System.Numerics.Vector3 towards, System.Numerics.Vector3 colour)
        {
            var strength = Mathf.Max(colour.X, colour.Y, colour.Z);
            light.enabled = towards.Y > 0 && strength > 0;
            if (!light.enabled) return;
            light.intensity = strength;
            light.color = Shown(colour / strength);
            light.transform.rotation = Quaternion.LookRotation(new Vector3(-towards.X, -towards.Y, -towards.Z));
        }

        static Vector4 Linear(System.Numerics.Vector3 v) => new(v.X, v.Y, v.Z, 0);
        /// <summary>Unity's own colour settings expect the values of a screen, not of light.</summary>
        static Color Shown(System.Numerics.Vector3 v) => new Color(v.X, v.Y, v.Z).gamma;
    }
}
