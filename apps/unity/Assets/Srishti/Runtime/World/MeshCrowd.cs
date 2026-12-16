using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Draws many copies of a few meshes. Each frame the owner picks which copies to draw as which mesh;
    /// the shader finds a copy's number at _Picked[_PickedFrom + instance].
    /// </summary>
    sealed class MeshCrowd : IDisposable
    {
        static readonly int Picked = Shader.PropertyToID("_Picked");
        static readonly int PickedFrom = Shader.PropertyToID("_PickedFrom");

        sealed class Draw
        {
            public Mesh Mesh;
            public Material[] Parts;
            public ShadowCastingMode Shadows;
            public readonly List<uint> Copies = new();
            public readonly MaterialPropertyBlock Look = new();
        }

        readonly List<Draw> _draws = new();
        readonly GraphicsBuffer _picked;
        readonly uint[] _picks;

        /// <summary>Copies picked this frame.</summary>
        public int Count { get; private set; }

        /// <param name="most">Most copies in one frame; more are left out.</param>
        public MeshCrowd(int most)
        {
            _picks = new uint[most];
            _picked = new GraphicsBuffer(GraphicsBuffer.Target.Structured, most, sizeof(uint));
        }

        /// <summary>Adds a mesh to draw copies of, and returns its number.</summary>
        /// <param name="parts">A material for each of the mesh's parts.</param>
        /// <param name="shadow">Draws only its shadow.</param>
        public int Add(Mesh mesh, Material[] parts, bool shadow)
        {
            var draw = new Draw { Mesh = mesh, Parts = parts, Shadows = shadow ? ShadowCastingMode.ShadowsOnly : ShadowCastingMode.Off };
            draw.Look.SetBuffer(Picked, _picked);
            _draws.Add(draw);
            return _draws.Count - 1;
        }

        /// <summary>Shader values of one mesh.</summary>
        public MaterialPropertyBlock Look(int mesh) => _draws[mesh].Look;

        public void SetBuffer(int name, GraphicsBuffer buffer)
        {
            foreach (var draw in _draws) draw.Look.SetBuffer(name, buffer);
        }

        public void Clear()
        {
            foreach (var draw in _draws) draw.Copies.Clear();
            Count = 0;
        }

        public void Pick(int mesh, int copy)
        {
            if (Count >= _picks.Length) return;
            _draws[mesh].Copies.Add((uint)copy);
            Count++;
        }

        public void Show()
        {
            var from = 0;
            foreach (var draw in _draws)
            {
                if (draw.Copies.Count == 0) continue;
                draw.Copies.CopyTo(_picks, from);
                draw.Look.SetInteger(PickedFrom, from);
                from += draw.Copies.Count;
                for (var part = 0; part < draw.Mesh.subMeshCount; part++)
                {
                    if (draw.Mesh.GetIndexCount(part) == 0) continue;
                    var how = new RenderParams(draw.Parts[part])
                    {
                        worldBounds = new Bounds(Vector3.zero, Vector3.one * 100_000),
                        matProps = draw.Look,
                        shadowCastingMode = draw.Shadows,
                        receiveShadows = true,
                    };
                    Graphics.RenderMeshPrimitives(how, draw.Mesh, part, draw.Copies.Count);
                }
            }
            if (from > 0) _picked.SetData(_picks, 0, 0, from);
        }

        public void Dispose() => _picked.Dispose();
    }
}
