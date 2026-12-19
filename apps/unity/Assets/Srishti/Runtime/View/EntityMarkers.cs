using System.Collections.Generic;
using Srishti.Core.Protocol;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Marks people and animals that are too far away to make out, in the web observer's colours and drawn
    /// larger than they are so that they can be found. <see cref="FigureView"/> shows the nearer ones.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class EntityMarkers : MonoBehaviour
    {
        /// <summary>Most instances Unity takes in one call, with room to spare.</summary>
        const int PerCall = 500;
        /// <summary>Least height on a screen 1080 pixels high, for someone 1.7 m tall.</summary>
        const float LeastPixels = 9;

        static readonly int BaseColor = Shader.PropertyToID("_BaseColor");

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] FigureView figures;
        [SerializeField] Camera view;
        [SerializeField] Mesh capsule;
        [SerializeField] Material material;

        sealed class Batch
        {
            public Material Material;
            public readonly List<Matrix4x4> Places = new();
        }

        readonly Dictionary<Color, Batch> _movers = new();

        void OnDestroy()
        {
            foreach (var batch in _movers.Values) Destroy(batch.Material);
        }

        /// <summary>Metres up to which something of this height is drawn at its true size.</summary>
        public static float TrueUpTo(float height, Camera view) => height / DrawnHeight(0, 1, view, height);

        /// <summary>How tall a figure is drawn at this distance.</summary>
        public static float DrawnHeight(float height, float away, Camera view) => DrawnHeight(height, away, view, height);

        static float DrawnHeight(float least, float away, Camera view, float height)
        {
            var screen = 2 * away * Mathf.Tan(view.fieldOfView * Mathf.Deg2Rad / 2);
            // Small animals stay smaller than people.
            return Mathf.Max(least, screen * LeastPixels / 1080 * Mathf.Sqrt(height / 1.7f));
        }

        void LateUpdate()
        {
            if (!landscape.Ready || !client.Store.HasWorld) return;
            PlaceMovers();
            Draw();
        }

        void PlaceMovers()
        {
            foreach (var batch in _movers.Values) batch.Places.Clear();
            var eye = view.transform.position;
            foreach (var id in client.Tracks.Ids)
            {
                if (figures.Shows(id) || client.Tracks.LiesIn(id) is { IsHidden: true }) continue;
                client.Tracks.TryPosition(id, out var p);
                var body = client.Store.Entities[id].Record.Body;
                var feet = landscape.OnSurface(p.X, p.Y);
                var height = DrawnHeight(Figure.HeightOf(body), Vector3.Distance(eye, feet), view);
                // Unity's capsule is 2 high and 1 wide.
                var size = new Vector3(height * 0.3f, height / 2, height * 0.3f);
                At(ColourOf(body)).Places.Add(Matrix4x4.TRS(feet + Vector3.up * (height / 2), Quaternion.identity, size));
            }
        }

        Batch At(Color colour)
        {
            if (_movers.TryGetValue(colour, out var batch)) return batch;
            batch = new Batch { Material = new Material(material) };
            batch.Material.SetColor(BaseColor, colour);
            return _movers[colour] = batch;
        }

        void Draw()
        {
            foreach (var batch in _movers.Values)
            {
                var how = new RenderParams(batch.Material)
                {
                    worldBounds = new Bounds(Vector3.zero, Vector3.one * 100_000),
                    shadowCastingMode = ShadowCastingMode.On,
                    receiveShadows = true,
                };
                for (var i = 0; i < batch.Places.Count; i += PerCall)
                    Graphics.RenderMeshInstanced(how, capsule, 0, batch.Places, Mathf.Min(PerCall, batch.Places.Count - i), i);
            }
        }

        // From apps/web/src/world3d/palette.ts.
        static Color ColourOf(Body body) => body switch
        {
            HumanBody => new Color(0.93f, 0.66f, 0.42f),
            AnimalBody animal => animal.Species switch
            {
                Species.Deer => new Color(0.7f, 0.5f, 0.3f),
                Species.Rabbit => new Color(0.85f, 0.82f, 0.76f),
                Species.Boar => new Color(0.35f, 0.25f, 0.2f),
                _ => new Color(0.45f, 0.47f, 0.5f),
            },
            _ => new Color(0.6f, 0.55f, 0.45f),
        };
    }
}
