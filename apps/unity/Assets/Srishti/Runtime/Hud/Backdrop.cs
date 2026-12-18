using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Experimental.Rendering;
using UnityEngine.Rendering;
using UnityEngine.Rendering.RenderGraphModule;
using UnityEngine.Rendering.RenderGraphModule.Util;
using UnityEngine.Rendering.Universal;
using UnityEngine.UIElements;

namespace Srishti.Runtime.Hud
{
    /// <summary>
    /// Frosted glass, as the web's backdrop blur: after the world is drawn, a quarter-size copy of
    /// the picture is blurred, and every glass panel shows the part of it behind itself under its
    /// tint. Nothing is copied while no panel is on screen. Off, the panels are plain tinted glass.
    /// </summary>
    public sealed class Backdrop
    {
        const int Shrink = 4;
        const float FindPanelsEvery = 0.5f;
        static readonly int FullTexel = Shader.PropertyToID("_FullTexel"), SmallTexel = Shader.PropertyToID("_SmallTexel");

        readonly VisualElement _root, _hud;
        readonly Camera _view;
        readonly Material _material;
        readonly BlurPass _pass;
        readonly List<VisualElement> _panels = new(), _seen = new();
        readonly Dictionary<VisualElement, Rect> _placed = new();
        float _findAt;
        bool _isOn;

        public Backdrop(VisualElement root, VisualElement hud, Camera view)
        {
            (_root, _hud, _view) = (root, hud, view);
            var shader = Resources.Load<Shader>("BackdropBlur");
            if (shader != null && shader.isSupported) _material = new Material(shader) { hideFlags = HideFlags.HideAndDontSave };
            _pass = new BlurPass(_material);
            RenderPipelineManager.beginCameraRendering += OnCamera;
        }

        /// <summary>False where the blur shader cannot run; the panels then stay plain glass.</summary>
        public bool CanBlur => _material != null;

        public bool IsOn
        {
            get => _isOn;
            set
            {
                value &= CanBlur;
                if (_isOn == value) return;
                _isOn = value;
                if (!value) Forget();
                _findAt = 0;
            }
        }

        public void Dispose()
        {
            RenderPipelineManager.beginCameraRendering -= OnCamera;
            Forget();
            _pass.Release();
            if (_material != null) Object.Destroy(_material);
        }

        void Forget()
        {
            _hud.RemoveFromClassList("blurred");
            foreach (var panel in _placed.Keys) panel.style.backgroundImage = StyleKeyword.Null;
            _placed.Clear();
        }

        /// <summary>Something else than the world lies behind the panels now.</summary>
        public bool IsCovered { get; set; }

        /// <summary>Keeps each panel's piece of the blurred picture under it as it moves.</summary>
        public void Update()
        {
            _pass.IsWanted = false;
            if (!_isOn || _root.panel == null) return;
            if (IsCovered)
            {
                if (_placed.Count > 0) Forget();
                return;
            }
            if (Time.unscaledTime >= _findAt)
            {
                _findAt = Time.unscaledTime + FindPanelsEvery;
                _panels.Clear();
                _hud.Query(className: "panel").ToList(_panels);
            }
            _seen.Clear();
            foreach (var panel in _panels)
                if (Seen(panel)) _seen.Add(panel);
            // The first blurred picture comes from the frame after a panel is first seen.
            _pass.IsWanted = _seen.Count > 0;
            var screen = _root.layout;
            // Panels are only see-through over a picture that is being kept up; without one, as
            // where the camera draws straight to the screen, they stay plain tinted glass.
            if (!(screen.width > 0) || _pass.DrewFrame < Time.frameCount - 3 || _pass.Result?.rt is not { } picture)
            {
                if (_placed.Count > 0) Forget();
                return;
            }
            _hud.AddToClassList("blurred");
            var image = new StyleBackground(Background.FromRenderTexture(picture));
            var size = new StyleBackgroundSize(new BackgroundSize(screen.width, screen.height));
            foreach (var panel in _seen)
            {
                var at = panel.worldBound;
                var place = new Rect(at.x, at.y, screen.width, screen.height);
                if (_placed.TryGetValue(panel, out var before) && before == place && panel.style.backgroundImage.value.renderTexture == picture) continue;
                _placed[panel] = place;
                panel.style.backgroundImage = image;
                panel.style.backgroundSize = size;
                panel.style.backgroundPositionX = new BackgroundPosition(BackgroundPositionKeyword.Left, -at.x);
                panel.style.backgroundPositionY = new BackgroundPosition(BackgroundPositionKeyword.Top, -at.y);
            }
        }

        static bool Seen(VisualElement panel)
        {
            for (var e = panel; e != null; e = e.parent)
                if (e.resolvedStyle.display == DisplayStyle.None || e.resolvedStyle.visibility == Visibility.Hidden || e.resolvedStyle.opacity <= 0.01f) return false;
            return true;
        }

        void OnCamera(ScriptableRenderContext context, Camera camera)
        {
            if (!_pass.IsWanted || camera != _view || camera.cameraType != CameraType.Game) return;
            camera.GetUniversalAdditionalCameraData().scriptableRenderer.EnqueuePass(_pass);
        }

        sealed class BlurPass : ScriptableRenderPass
        {
            readonly Material _material;
            RTHandle _a, _b;

            public bool IsWanted;
            /// <summary>The last frame a blurred picture was made in.</summary>
            public int DrewFrame = -100;
            /// <summary>The blurred picture of the last frame drawn.</summary>
            public RTHandle Result => _b;

            public BlurPass(Material material)
            {
                _material = material;
                renderPassEvent = RenderPassEvent.AfterRenderingPostProcessing;
            }

            public void Release()
            {
                _a?.Release();
                _b?.Release();
            }

            public override void RecordRenderGraph(RenderGraph graph, ContextContainer frame)
            {
                var resources = frame.Get<UniversalResourceData>();
                if (_material == null || resources.isActiveTargetBackBuffer) return;
                var full = frame.Get<UniversalCameraData>().cameraTargetDescriptor;
                var small = new RenderTextureDescriptor(Mathf.Max(1, full.width / Shrink), Mathf.Max(1, full.height / Shrink), GraphicsFormat.R8G8B8A8_SRGB, GraphicsFormat.None);
                RenderingUtils.ReAllocateHandleIfNeeded(ref _a, small, FilterMode.Bilinear, TextureWrapMode.Clamp, name: "Backdrop A");
                RenderingUtils.ReAllocateHandleIfNeeded(ref _b, small, FilterMode.Bilinear, TextureWrapMode.Clamp, name: "Backdrop B");
                _material.SetVector(FullTexel, new Vector4(1f / full.width, 1f / full.height));
                _material.SetVector(SmallTexel, new Vector4(1f / small.width, 1f / small.height));
                TextureHandle a = graph.ImportTexture(_a), b = graph.ImportTexture(_b);
                graph.AddBlitPass(new RenderGraphUtils.BlitMaterialParameters(resources.activeColorTexture, b, _material, 0), "Backdrop shrink");
                for (var i = 0; i < 2; i++)
                {
                    graph.AddBlitPass(new RenderGraphUtils.BlitMaterialParameters(b, a, _material, 1), "Backdrop blur across");
                    graph.AddBlitPass(new RenderGraphUtils.BlitMaterialParameters(a, b, _material, 2), "Backdrop blur down");
                }
                DrewFrame = Time.frameCount;
            }
        }
    }
}
