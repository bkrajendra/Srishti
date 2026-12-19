using System.Threading.Tasks;
using Srishti.Core.Landscape;
using Srishti.Core;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>Draws the land around the map, out to where the haze hides it.</summary>
    public sealed class HorizonView : MonoBehaviour
    {
        [SerializeField] LandscapeView landscape;
        [SerializeField] Material material;

        Mesh _mesh;
        MeshRenderer _drawn;

        void Awake()
        {
            _mesh = new Mesh { name = "Horizon", indexFormat = IndexFormat.UInt32 };
            var go = new GameObject(_mesh.name, typeof(MeshFilter), typeof(MeshRenderer));
            go.transform.SetParent(transform, false);
            go.GetComponent<MeshFilter>().sharedMesh = _mesh;
            _drawn = go.GetComponent<MeshRenderer>();
            _drawn.sharedMaterial = material;
            _drawn.shadowCastingMode = ShadowCastingMode.Off;
            _drawn.enabled = false;
        }

        /// <summary>The land around which the horizon lies now.</summary>
        public HeightField ShownFor { get; private set; }

        void OnEnable()
        {
            landscape.Built += Build;
            if (landscape.Ready) Build();
        }

        void OnDisable() => landscape.Built -= Build;

        void OnDestroy() => Destroy(_mesh);

        async void Build()
        {
            var heights = landscape.Heights;
            var seed = landscape.Seed;
            var around = await Work.Run(() => new Surroundings(heights, seed));
            // Another land may have come, or this object gone, in the meantime.
            if (this == null || landscape.Heights != heights) return;
            var points = new Vector3[around.Positions.Length / 3];
            for (var i = 0; i < points.Length; i++)
                points[i] = new Vector3(around.Positions[i * 3], around.Positions[i * 3 + 1], around.Positions[i * 3 + 2]);
            _mesh.Clear();
            _mesh.SetVertices(points);
            _mesh.SetTriangles(around.Triangles, 0);
            var rock = new Vector2[around.Rock.Length];
            for (var i = 0; i < rock.Length; i++) rock[i] = new Vector2(around.Rock[i], 0);
            _mesh.SetUVs(0, rock);
            _mesh.RecalculateNormals();
            _drawn.enabled = true;
            ShownFor = heights;
        }
    }
}
