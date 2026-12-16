using System.Collections.Generic;
using Srishti.Core.Landscape;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Grass around the camera, in square patches of ready-made blades. The shader sets each blade on the
    /// land and drops it where no grass grows, so the same place always has the same grass.
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class GrassView : MonoBehaviour
    {
        /// <summary>As in Grass.hlsl.</summary>
        const float PatchMetres = 5;
        const int MostPatches = 4096;
        const int NearBlades = 2600, FarBlades = 1000;

        static readonly int Patches = Shader.PropertyToID("_Patches");
        static readonly int PatchesFrom = Shader.PropertyToID("_PatchesFrom");
        static readonly int LandCorner = Shader.PropertyToID("_LandCorner");
        static readonly int LandSize = Shader.PropertyToID("_LandSize");
        static readonly int Between = Shader.PropertyToID("_Between");
        static readonly int LandHeights = Shader.PropertyToID("_LandHeights");
        static readonly int CoverA = Shader.PropertyToID("_CoverA");
        static readonly int CoverB = Shader.PropertyToID("_CoverB");

        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;
        [SerializeField] Material material;

        readonly Plane[] _sides = new Plane[6];
        readonly List<Vector2> _near = new(), _far = new();
        readonly List<MaterialPropertyBlock> _looks = new();
        readonly Vector2[] _corners = new Vector2[MostPatches];
        Mesh _nearMesh, _farMesh;
        GraphicsBuffer _patches;
        int _used, _shown;

        void OnEnable()
        {
            _nearMesh = Blades(NearBlades, 3, 0.0045f, 0.009f, 1);
            _farMesh = Blades(FarBlades, 1, 0.009f, 0.014f, 2);
            _patches = new GraphicsBuffer(GraphicsBuffer.Target.Structured, MostPatches, 2 * sizeof(float));
        }

        void OnDisable()
        {
            Destroy(_nearMesh);
            Destroy(_farMesh);
            _patches.Dispose();
        }

        /// <param name="segments">Pieces along a blade below its tip.</param>
        static Mesh Blades(int count, int segments, float thin, float wide, int seed)
        {
            var random = new System.Random(seed);
            float Next(float from, float to) => from + (to - from) * (float)random.NextDouble();
            var roots = new List<Vector3>();
            var ways = new List<Vector3>();
            var blades = new List<Vector4>();
            var triangles = new List<int>();
            for (var i = 0; i < count; i++)
            {
                var root = new Vector2(Next(0, PatchMetres), Next(0, PatchMetres));
                var turn = Next(0, 2 * Mathf.PI);
                var way = new Vector3(Mathf.Cos(turn), Next(0.1f, 0.75f), Mathf.Sin(turn));
                float width = Next(thin, wide), height = Next(0.25f, 0.7f), own = Next(0, 1), need = Next(0, 1);
                var first = roots.Count;
                for (var s = 0; s <= segments; s++)
                {
                    var t = s / (segments + 1f);
                    for (var side = -1; side <= 1; side += 2) Corner(t, side * width * (1 - t * t * 0.7f));
                    if (s == 0) continue;
                    var a = first + s * 2 - 2;
                    triangles.AddRange(new[] { a, a + 2, a + 1, a + 1, a + 2, a + 3 });
                }
                Corner(1, 0);
                var last = first + segments * 2;
                triangles.AddRange(new[] { last, last + 2, last + 1 });

                void Corner(float t, float half)
                {
                    roots.Add(new Vector3(root.x, root.y, t));
                    ways.Add(way);
                    blades.Add(new Vector4(half, height, own, need));
                }
            }
            var mesh = new Mesh { name = "Grass", indexFormat = IndexFormat.UInt32 };
            mesh.SetVertices(roots);
            mesh.SetNormals(ways);
            mesh.SetUVs(0, blades);
            mesh.SetTriangles(triangles, 0);
            mesh.UploadMeshData(true);
            return mesh;
        }

        void LateUpdate()
        {
            if (!landscape.Ready) return;
            var fine = QualitySettings.GetQualityLevel() > 0;
            float near = fine ? 22 : 13, reach = fine ? 75 : 45;
            var eye = view.transform.position;
            if (eye.y - landscape.SurfaceAt(eye.x, eye.z) > reach) return;
            GeometryUtility.CalculateFrustumPlanes(view, _sides);
            _used = _shown = 0;
            foreach (var piece in landscape.Pieces)
            {
                Find(piece, eye, near, reach);
                Show(piece, _nearMesh, _near, new Vector4(-1, 0, near * 0.6f, near));
                Show(piece, _farMesh, _far, new Vector4(near * 0.5f, near, reach * 0.55f, reach));
            }
            if (_shown > 0) _patches.SetData(_corners, 0, 0, _shown);
        }

        void Show(LandscapeView.Piece piece, Mesh mesh, List<Vector2> patches, Vector4 between)
        {
            var n = Mathf.Min(patches.Count, MostPatches - _shown);
            if (n == 0) return;
            patches.CopyTo(0, _corners, _shown, n);
            if (_used == _looks.Count) _looks.Add(new MaterialPropertyBlock());
            var look = _looks[_used++];
            look.SetBuffer(Patches, _patches);
            look.SetInteger(PatchesFrom, _shown);
            look.SetVector(LandCorner, piece.Corner);
            look.SetVector(LandSize, piece.Size);
            look.SetVector(Between, between);
            look.SetTexture(LandHeights, piece.Heights);
            look.SetTexture(CoverA, piece.CoverA);
            look.SetTexture(CoverB, piece.CoverB);
            _shown += n;
            var how = new RenderParams(material)
            {
                worldBounds = new Bounds(Vector3.zero, Vector3.one * 100_000),
                matProps = look,
                shadowCastingMode = ShadowCastingMode.Off,
                receiveShadows = true,
            };
            Graphics.RenderMeshPrimitives(how, mesh, 0, n);
        }

        /// <summary>The patches of one block of land that are in view and within reach.</summary>
        void Find(LandscapeView.Piece piece, Vector3 eye, float near, float reach)
        {
            _near.Clear();
            _far.Clear();
            const float half = PatchMetres / 2;
            int x0 = Patch(eye.x - reach - piece.Corner.x, piece.Size.x), x1 = Patch(eye.x + reach + PatchMetres - piece.Corner.x, piece.Size.x);
            int y0 = Patch(eye.z - reach - piece.Corner.z, piece.Size.z), y1 = Patch(eye.z + reach + PatchMetres - piece.Corner.z, piece.Size.z);
            for (var y = y0; y < y1; y++)
                for (var x = x0; x < x1; x++)
                {
                    var corner = new Vector2(piece.Corner.x + x * PatchMetres, piece.Corner.z + y * PatchMetres);
                    var middle = new Vector3(corner.x + half, 0, corner.y + half);
                    var away = new Vector2(middle.x - eye.x, middle.z - eye.z).magnitude;
                    if (away - half * 1.5f > reach) continue;
                    middle.y = landscape.Heights.At(TileSpace.ToTiles(middle.x), TileSpace.ToTiles(middle.z));
                    if (!InView(middle)) continue;
                    if (away - half * 1.5f < near) _near.Add(corner);
                    if (away + half * 1.5f > near * 0.5f) _far.Add(corner);
                }
        }

        /// <summary>Blocks of land begin and end on whole patches.</summary>
        static int Patch(float metres, float size) => Mathf.Clamp(Mathf.FloorToInt(metres / PatchMetres), 0, Mathf.RoundToInt(size / PatchMetres));

        bool InView(Vector3 middle)
        {
            // Steep land rises as much as it runs.
            const float radius = PatchMetres * 1.3f;
            for (var i = 0; i < 5; i++)
                if (_sides[i].GetDistanceToPoint(middle) < -radius) return false;
            return true;
        }
    }
}
