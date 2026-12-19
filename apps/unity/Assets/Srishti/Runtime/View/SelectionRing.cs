using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.View;
using Srishti.Runtime.World;
using UnityEngine;
using UnityEngine.Rendering;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Marks the selection: a ring floating over a person or animal whose bright part is their health, or a
    /// ring on the ground around anything else. Settlements have an outline of their own (<see cref="SettlementView"/>).
    /// </summary>
    [DefaultExecutionOrder(100)]
    public sealed class SelectionRing : MonoBehaviour
    {
        const int Turn = 64, Around = 8;
        const float Thickness = 0.14f;
        /// <summary>Least radius as a share of the distance, so the ring can be found from far away.</summary>
        const float LeastRadius = 0.011f;
        /// <summary>Least angle in degrees at which the camera sees the ring.</summary>
        const float LeastTilt = 30;

        static readonly int BaseColor = Shader.PropertyToID("_BaseColor");
        static readonly Color Unknown = new(1, 0.85f, 0.2f);
        static readonly Color Back = new(0.08f, 0.09f, 0.1f);

        [SerializeField] Selection selection;
        [SerializeField] LandscapeView landscape;
        [SerializeField] Camera view;
        [SerializeField] Material material;

        Transform _halo;
        Mesh _backMesh, _arcMesh;
        Material _backMaterial, _arcMaterial, _groundMaterial;
        LineRenderer _ground;
        /// <summary>Share of the ring that the arc mesh covers.</summary>
        float _arc = -1;

        void Awake()
        {
            _backMaterial = Painted(Back);
            _arcMaterial = Painted(Unknown);
            _groundMaterial = Painted(Unknown);
            _halo = new GameObject("Selection halo").transform;
            _halo.SetParent(transform, false);
            _backMesh = new Mesh { name = "Halo" };
            _arcMesh = new Mesh { name = "Health arc" };
            Tube(_backMesh, 1, Thickness * 0.75f);
            Part("Back", _backMesh, _backMaterial);
            Part("Arc", _arcMesh, _arcMaterial);
            _halo.gameObject.SetActive(false);

            var ground = new GameObject("Selection on the ground");
            ground.transform.SetParent(transform, false);
            _ground = ground.AddComponent<LineRenderer>();
            _ground.sharedMaterial = _groundMaterial;
            _ground.loop = true;
            _ground.shadowCastingMode = ShadowCastingMode.Off;
            _ground.receiveShadows = false;
            _ground.enabled = false;
        }

        void OnDestroy()
        {
            foreach (var made in new Object[] { _backMesh, _arcMesh, _backMaterial, _arcMaterial, _groundMaterial }) Destroy(made);
        }

        void OnEnable()
        {
            selection.Changed += OnSelected;
            landscape.Built += OnSelected;
            OnSelected();
        }

        void OnDisable()
        {
            selection.Changed -= OnSelected;
            landscape.Built -= OnSelected;
        }

        Material Painted(Color colour)
        {
            var made = new Material(material);
            made.SetColor(BaseColor, colour);
            return made;
        }

        void Part(string part, Mesh mesh, Material paint)
        {
            var go = new GameObject(part, typeof(MeshFilter), typeof(MeshRenderer));
            go.transform.SetParent(_halo, false);
            go.GetComponent<MeshFilter>().sharedMesh = mesh;
            var drawn = go.GetComponent<MeshRenderer>();
            drawn.sharedMaterial = paint;
            drawn.shadowCastingMode = ShadowCastingMode.Off;
            drawn.receiveShadows = false;
        }

        void OnSelected()
        {
            var placed = selection.TryPlace(out var centre, out var height);
            _halo.gameObject.SetActive(placed && selection.IsMover);
            _ground.enabled = placed && selection.Entity != null && !selection.IsMover;
            if (!_ground.enabled) return;
            var radius = Figure.RadiusOf(selection.Entity.Record.Body);
            var points = Mathf.Clamp(Mathf.CeilToInt(radius * 2), 48, 512);
            _ground.positionCount = points;
            for (var i = 0; i < points; i++)
            {
                var a = i * 2 * Mathf.PI / points;
                float x = centre.x + Mathf.Cos(a) * radius, z = centre.z + Mathf.Sin(a) * radius;
                _ground.SetPosition(i, new Vector3(x, landscape.SurfaceAt(x, z) + 0.35f, z));
            }
        }

        // After the camera has moved.
        void LateUpdate()
        {
            if (!selection.TryPlace(out var feet, out var height)) return;
            var eye = view.transform.position;
            var away = Vector3.Distance(eye, feet);
            if (_ground.enabled)
            {
                _ground.widthMultiplier = Mathf.Max(0.15f, away * 0.004f);
                return;
            }
            var radius = Mathf.Max(Mathf.Clamp(height * 0.28f, 0.12f, 0.4f), away * LeastRadius);
            var bob = Mathf.Sin(Time.unscaledTime / 0.45f) * radius * 0.08f;
            var top = EntityMarkers.DrawnHeight(height, away, view);
            _halo.position = feet + Vector3.up * (top + radius * 0.6f + bob);
            _halo.localScale = Vector3.one * radius;
            // The arc starts on the far side of the ring, so it reads like a dial. From low down the ring
            // leans towards the camera; edge-on it could not be read.
            var towards = _halo.position - eye;
            var above = -Mathf.Asin(towards.normalized.y) * Mathf.Rad2Deg;
            _halo.rotation = Quaternion.Euler(-Mathf.Max(0, LeastTilt - above), Mathf.Atan2(towards.x, towards.z) * Mathf.Rad2Deg, 0);

            var share = selection.Health is { } health ? Mathf.Clamp01(health) : 1;
            _arcMaterial.SetColor(BaseColor, selection.Health is { } h ? ColourOf(HealthBands.Of(h)) : Unknown);
            if (Mathf.Abs(share - _arc) < 0.01f) return;
            _arc = share;
            Tube(_arcMesh, share, Thickness);
        }

        static Color ColourOf(HealthBand band) => band switch
        {
            HealthBand.Well => new Color(0.3f, 0.85f, 0.4f),
            HealthBand.Weak => new Color(1, 0.7f, 0.15f),
            _ => new Color(0.95f, 0.25f, 0.2f),
        };

        /// <summary>Part of a ring of radius 1, clockwise from +z as seen from above.</summary>
        static void Tube(Mesh into, float share, float thickness)
        {
            into.Clear();
            if (share < 0.02f) return;
            var steps = Mathf.Max(2, Mathf.CeilToInt(Turn * share));
            var points = new List<Vector3>();
            var triangles = new List<int>();
            for (var i = 0; i <= steps; i++)
            {
                var a = i * share * 2 * Mathf.PI / steps;
                var outwards = new Vector3(Mathf.Sin(a), 0, Mathf.Cos(a));
                for (var j = 0; j < Around; j++)
                {
                    var b = j * 2 * Mathf.PI / Around;
                    points.Add(outwards * (1 + Mathf.Cos(b) * thickness) + Vector3.up * (Mathf.Sin(b) * thickness));
                    if (i == steps) continue;
                    int here = i * Around + j, beside = i * Around + (j + 1) % Around;
                    triangles.AddRange(new[] { here, here + Around, beside, beside, here + Around, beside + Around });
                }
            }
            into.SetVertices(points);
            into.SetTriangles(triangles, 0);
            into.RecalculateNormals();
        }
    }
}
