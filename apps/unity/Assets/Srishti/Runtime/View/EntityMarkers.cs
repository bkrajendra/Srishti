using System.Collections.Generic;
using Srishti.Core.Protocol;
using Srishti.Core.World;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Plain shapes standing in for people, animals, resources and buildings until phases 5 and 6 bring
    /// models: capsules and blocks in the web observer's colours, at true size. Far from the camera, people
    /// and animals are drawn larger so that they can be found.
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
        [SerializeField] Camera view;
        [SerializeField] Mesh capsule;
        [SerializeField] Mesh block;
        [SerializeField] Material material;

        sealed class Batch
        {
            public Material Material;
            public readonly List<Matrix4x4> Places = new();
        }

        readonly Dictionary<Color, Batch> _movers = new();
        readonly Dictionary<Color, Batch> _fixed = new();
        bool _fixedChanged = true;

        void OnEnable()
        {
            client.Store.SnapshotApplied += OnWorldChanged;
            client.Store.Spawned += OnEntityChanged;
            client.Store.Reshaped += OnEntityChanged;
            client.Store.Despawned += OnEntityChanged;
            landscape.Built += OnWorldChanged;
        }

        void OnDisable()
        {
            client.Store.SnapshotApplied -= OnWorldChanged;
            client.Store.Spawned -= OnEntityChanged;
            client.Store.Reshaped -= OnEntityChanged;
            client.Store.Despawned -= OnEntityChanged;
            landscape.Built -= OnWorldChanged;
        }

        void OnDestroy()
        {
            foreach (var batch in _movers.Values) Destroy(batch.Material);
            foreach (var batch in _fixed.Values) Destroy(batch.Material);
        }

        void OnWorldChanged() => _fixedChanged = true;
        void OnEntityChanged(WorldEntity entity) => _fixedChanged |= !entity.IsMover;

        /// <summary>How tall a figure is drawn at this distance.</summary>
        public static float DrawnHeight(float height, float away, Camera view)
        {
            var screen = 2 * away * Mathf.Tan(view.fieldOfView * Mathf.Deg2Rad / 2);
            // Small animals stay smaller than people.
            return Mathf.Max(height, screen * LeastPixels / 1080 * Mathf.Sqrt(height / 1.7f));
        }

        void LateUpdate()
        {
            if (!landscape.Ready || !client.Store.HasWorld) return;
            if (_fixedChanged) PlaceFixed();
            PlaceMovers();
            Draw(_fixed, block, ShadowCastingMode.Off);
            Draw(_movers, capsule, ShadowCastingMode.On);
        }

        void PlaceMovers()
        {
            foreach (var batch in _movers.Values) batch.Places.Clear();
            var eye = view.transform.position;
            foreach (var id in client.Tracks.Ids)
            {
                client.Tracks.TryPosition(id, out var p);
                var body = client.Store.Entities[id].Record.Body;
                var feet = landscape.OnSurface(p.X, p.Y);
                var height = DrawnHeight(Figure.HeightOf(body), Vector3.Distance(eye, feet), view);
                // Unity's capsule is 2 high and 1 wide.
                var size = new Vector3(height * 0.3f, height / 2, height * 0.3f);
                At(_movers, ColourOf(body)).Places.Add(Matrix4x4.TRS(feet + Vector3.up * (height / 2), Quaternion.identity, size));
            }
        }

        void PlaceFixed()
        {
            _fixedChanged = false;
            foreach (var batch in _fixed.Values) batch.Places.Clear();
            foreach (var entity in client.Store.Entities.Values)
            {
                if (entity.IsMover) continue;
                var body = entity.Record.Body;
                var height = Figure.HeightOf(body);
                var width = body is StructureBody ? 3.5f : height;
                var feet = landscape.OnSurface(entity.X, entity.Y);
                At(_fixed, ColourOf(body)).Places.Add(Matrix4x4.TRS(feet + Vector3.up * (height / 2), Quaternion.identity, new Vector3(width, height, width)));
            }
        }

        Batch At(Dictionary<Color, Batch> batches, Color colour)
        {
            if (batches.TryGetValue(colour, out var batch)) return batch;
            batch = new Batch { Material = new Material(material) };
            batch.Material.SetColor(BaseColor, colour);
            return batches[colour] = batch;
        }

        void Draw(Dictionary<Color, Batch> batches, Mesh mesh, ShadowCastingMode shadows)
        {
            foreach (var batch in batches.Values)
            {
                var how = new RenderParams(batch.Material)
                {
                    worldBounds = new Bounds(Vector3.zero, Vector3.one * 100_000),
                    shadowCastingMode = shadows,
                    receiveShadows = true,
                };
                for (var i = 0; i < batch.Places.Count; i += PerCall)
                    Graphics.RenderMeshInstanced(how, mesh, 0, batch.Places, Mathf.Min(PerCall, batch.Places.Count - i), i);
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
            ResourceBody resource => resource.Kind switch
            {
                ResourceKind.Water => new Color(0.3f, 0.6f, 0.9f),
                ResourceKind.Berries => new Color(0.62f, 0.16f, 0.32f),
                ResourceKind.Wood => new Color(0.16f, 0.36f, 0.17f),
                ResourceKind.Clay => new Color(0.72f, 0.42f, 0.26f),
                ResourceKind.Fibre => new Color(0.75f, 0.78f, 0.36f),
                ResourceKind.Ore => new Color(0.36f, 0.58f, 0.5f),
                _ => new Color(0.62f, 0.62f, 0.6f),
            },
            _ => new Color(0.6f, 0.55f, 0.45f),
        };
    }
}
