using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Srishti.Core.Figures;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Unity.Profiling;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

/// <summary>
/// Throwaway: in play mode it takes the pictures of the MPFB male beside the current human, then times
/// 160 of each. Both go to Logs/Spike in the project.
/// </summary>
public sealed class SpikeStage : MonoBehaviour
{
    const int People = 160, Across = 16;
    const float WarmSeconds = 1, TimedSeconds = 2.2f;
    const int Rounds = 6;
    const string Out = "Logs/Spike/";

    public GameObject ours, mpfb;
    public Material skybox;
    public VolumeProfile profile;

    Camera _view;
    RenderTexture _picture;
    readonly Vector4[] _parts = new Vector4[FigureLook.Parts];

    IEnumerator Start()
    {
        Application.runInBackground = true;
        QualitySettings.SetQualityLevel(0);
        QualitySettings.vSyncCount = 0;
        Application.targetFrameRate = -1;
        Directory.CreateDirectory(Out);
        Light();
        _view = new GameObject("View").AddComponent<Camera>();
        _view.fieldOfView = 40;
        _view.nearClipPlane = 0.05f;
        _view.GetUniversalAdditionalCameraData().renderPostProcessing = true;
        // Always the same size, whatever the Game view has.
        _picture = new RenderTexture(1920, 1080, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
        _view.targetTexture = _picture;

        yield return Pictures();
        yield return Times();
        File.WriteAllText(Out + "done.txt", "done");
    }

    void Light()
    {
        const double minute = 600;
        var toSun = SunPath.SunDirection(minute, 20);
        var toMoon = SunPath.MoonDirection(minute, 20);
        var look = new SkyLook(toSun, toMoon, minute);
        var sun = new GameObject("Sun").AddComponent<Light>();
        sun.type = LightType.Directional;
        sun.shadows = LightShadows.Soft;
        var light = V(look.Sun);
        sun.intensity = Mathf.Max(light.x, light.y, light.z);
        sun.color = new Color(light.x / sun.intensity, light.y / sun.intensity, light.z / sun.intensity).gamma;
        // Over the shoulder of who takes the picture, rather than where the world's clock has it.
        sun.transform.rotation = Quaternion.Euler(42, 35, 0);
        RenderSettings.sun = sun;
        RenderSettings.skybox = skybox;
        RenderSettings.ambientMode = AmbientMode.Trilight;
        RenderSettings.ambientSkyColor = C(look.FromSky);
        RenderSettings.ambientEquatorColor = C(look.FromSide);
        RenderSettings.ambientGroundColor = C(look.FromGround);
        Shader.SetGlobalVector("_SkyZenith", V(look.Zenith));
        Shader.SetGlobalVector("_SkyHorizon", V(look.Horizon));
        Shader.SetGlobalVector("_SkyGlow", V(look.Glow));
        Shader.SetGlobalVector("_SkySun", V(toSun));
        Shader.SetGlobalVector("_SkyMoon", V(toMoon));
        Shader.SetGlobalVector("_SkySunLight", light);
        Shader.SetGlobalVector("_SkyMoonLight", V(look.Moon));
        Shader.SetGlobalVector("_Air", new Vector4(look.Haze, 1 / 900f, 0, 1 / 28f));
        var volume = gameObject.AddComponent<Volume>();
        volume.sharedProfile = profile;
        var eye = gameObject.AddComponent<Volume>();
        eye.priority = 1;
        eye.profile = ScriptableObject.CreateInstance<VolumeProfile>();
        var opens = eye.profile.Add<ColorAdjustments>();
        opens.postExposure.Override(look.Exposure);

        var ground = GameObject.CreatePrimitive(PrimitiveType.Plane);
        ground.transform.localScale = Vector3.one * 20;
        var earth = new Material(Shader.Find("Universal Render Pipeline/Lit")) { color = new Color(0.36f, 0.33f, 0.22f) };
        earth.SetFloat("_Smoothness", 0.05f);
        ground.GetComponent<Renderer>().sharedMaterial = earth;
    }

    static Vector4 V(System.Numerics.Vector3 v) => new(v.X, v.Y, v.Z, 0);
    static Color C(System.Numerics.Vector3 v) => new Color(v.X, v.Y, v.Z).gamma;

    GameObject Person(GameObject prefab, Vector3 at, float yaw, string clip, float phase, long id, bool plain = false)
    {
        var made = Instantiate(prefab, at, Quaternion.Euler(0, yaw, 0));
        var look = FigureLook.OfHuman(id, Sex.Male, 25);
        for (var i = 0; i < _parts.Length; i++) _parts[i] = plain ? Vector4.one : new Vector4(look.Tints[i].X, look.Tints[i].Y, look.Tints[i].Z, 1);
        var block = new MaterialPropertyBlock();
        block.SetVectorArray("_Parts", _parts);
        foreach (var skin in made.GetComponentsInChildren<SkinnedMeshRenderer>()) skin.SetPropertyBlock(block);
        if (!plain) made.transform.localScale = Vector3.one * look.Size;
        made.GetComponentInChildren<Animator>().Play(clip, 0, phase);
        return made;
    }

    List<GameObject> Crowd(GameObject prefab)
    {
        var all = new List<GameObject>();
        for (var i = 0; i < People; i++)
            all.Add(Person(prefab, new Vector3((i % Across - (Across - 1) / 2f) * 1.3f, 0, i / Across * 1.5f), 180 + (i * 53 % 50 - 25), i % 2 == 0 ? "walk" : "idle", i * 0.618f % 1, i + 1));
        return all;
    }

    void Look(Vector3 from, Vector3 at)
    {
        _view.transform.position = from;
        _view.transform.LookAt(at);
    }

    void LookAtCrowd() => Look(new Vector3(0, 5.5f, -15), new Vector3(0, 0.6f, 5));

    IEnumerator Shoot(string name)
    {
        for (var i = 0; i < 4; i++) yield return null;
        yield return new WaitForEndOfFrame();
        RenderTexture.active = _picture;
        var flat = new Texture2D(_picture.width, _picture.height, TextureFormat.RGB24, false);
        flat.ReadPixels(new Rect(0, 0, _picture.width, _picture.height), 0, 0);
        RenderTexture.active = null;
        File.WriteAllBytes($"{Out}mpfb-spike-{name}.jpg", flat.EncodeToJPG(90));
        Destroy(flat);
    }

    IEnumerator Pictures()
    {
        foreach (var (name, yaw, clip, phase) in new[] { ("front", 180f, "idle", 0.1f), ("three-quarter", 140f, "idle", 0.5f), ("walk", 105f, "walk", 0.02f), ("walk-passing", 105f, "walk", 0.27f) })
        {
            var left = Person(ours, new Vector3(-0.6f, 0, 0), yaw, clip, phase, 1, true);
            var right = Person(mpfb, new Vector3(0.6f, 0, 0), yaw, clip, phase, 1, true);
            foreach (var one in new[] { left, right }) one.GetComponentInChildren<Animator>().speed = 0;
            Look(new Vector3(0, 1.25f, -3.4f), new Vector3(0, 0.92f, 0));
            yield return Shoot(name);
            if (name == "three-quarter")
            {
                Look(new Vector3(0.45f, 1.62f, -0.95f), new Vector3(0.6f, 1.55f, 0));
                yield return Shoot("face");
            }
            Destroy(left);
            Destroy(right);
            yield return null;
        }
        var crowd = Crowd(mpfb);
        LookAtCrowd();
        yield return new WaitForSeconds(0.7f);
        yield return Shoot("crowd");
        foreach (var one in crowd) Destroy(one);
        yield return null;
        crowd = Crowd(ours);
        yield return new WaitForSeconds(0.7f);
        yield return Shoot("crowd-current");
        foreach (var one in crowd) Destroy(one);
        yield return null;
    }

    IEnumerator Times()
    {
        LookAtCrowd();
        var report = new List<string> { "set,detail,round,frames,frame ms,main thread ms,render thread ms,gpu ms,triangles,vertices,draw calls,gfx memory MB" };
        for (var round = 1; round <= Rounds; round++)
            foreach (var (name, prefab, nearest) in new[] { ("none", null, false), ("current", ours, false), ("mpfb", mpfb, false), ("current", ours, true), ("mpfb", mpfb, true) })
            {
                var crowd = prefab == null ? new List<GameObject>() : Crowd(prefab);
                if (nearest)
                    foreach (var one in crowd) one.GetComponentInChildren<LODGroup>().ForceLOD(0);
                yield return new WaitForSeconds(WarmSeconds);
                var main = Record(ProfilerCategory.Internal, "CPU Main Thread Frame Time");
                var render = Record(ProfilerCategory.Internal, "CPU Render Thread Frame Time");
                var gpu = Record(ProfilerCategory.Render, "GPU Frame Time");
                var triangles = Record(ProfilerCategory.Render, "Triangles Count");
                var vertices = Record(ProfilerCategory.Render, "Vertices Count");
                var draws = Record(ProfilerCategory.Render, "Draw Calls Count");
                var memory = Record(ProfilerCategory.Memory, "Gfx Used Memory");
                var frames = new List<float>();
                for (var end = Time.realtimeSinceStartup + TimedSeconds; Time.realtimeSinceStartup < end;)
                {
                    yield return null;
                    frames.Add(Time.unscaledDeltaTime * 1000);
                }
                report.Add(string.Join(",", name, nearest ? "LOD0" : "LOD auto", round, frames.Count, Middle(frames).ToString("F2"), (Middle(main) / 1e6f).ToString("F2"), (Middle(render) / 1e6f).ToString("F2"),
                    (Middle(gpu) / 1e6f).ToString("F2"), Middle(triangles), Middle(vertices), Middle(draws), (Middle(memory) / 1048576f).ToString("F0")));
                foreach (var one in crowd) Destroy(one);
                foreach (var r in new[] { main, render, gpu, triangles, vertices, draws, memory }) r.Dispose();
                File.WriteAllLines(Out + "times.csv", report);
                yield return null;
            }
    }

    static ProfilerRecorder Record(ProfilerCategory category, string name) => ProfilerRecorder.StartNew(category, name, 4000);

    static float Middle(List<float> all) => all.OrderBy(x => x).ElementAt(all.Count / 2);

    static float Middle(ProfilerRecorder of)
    {
        if (!of.Valid || of.Count == 0) return -1;
        var all = of.ToArray().Select(s => (float)s.Value).Where(v => v > 0).ToList();
        return all.Count > 0 ? Middle(all) : 0;
    }
}
