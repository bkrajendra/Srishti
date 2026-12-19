using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Props;
using Srishti.Core.Protocol;
using Srishti.Core.View;
using Srishti.Runtime.World;
using UnityEngine;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// The embers that burn at night where people sleep: in front of a lean-to, and in a hut, from where
    /// they shine out of the door. Only those nearest to the camera are lit.
    /// </summary>
    public sealed class HearthView : MonoBehaviour
    {
        const int Most = 10;
        /// <summary>Metres from the camera within which embers are seen.</summary>
        const float Within = 260;
        const float ChooseEverySeconds = 0.5f, KindleSeconds = 1.5f;
        static readonly Color Embers = new(1, 0.52f, 0.2f);

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;
        [SerializeField] PropView props;
        [SerializeField] Camera view;

        sealed class Fire
        {
            public Light Light;
            public long Shelter;
            public bool Burns;
            public float Glow, Strength;
        }

        readonly Fire[] _fires = new Fire[Most];
        readonly List<(float Away, long Id)> _near = new();
        float _chooseAt;

        void Awake()
        {
            for (var i = 0; i < Most; i++)
            {
                var light = new GameObject("Embers").AddComponent<Light>();
                light.transform.SetParent(transform, false);
                light.color = Embers;
                light.shadows = LightShadows.None;
                light.enabled = false;
                _fires[i] = new Fire { Light = light };
            }
        }

        void Update()
        {
            if (!landscape.Ready || !client.Store.HasWorld) return;
            if (Time.unscaledTime >= _chooseAt)
            {
                _chooseAt = Time.unscaledTime + ChooseEverySeconds;
                Choose();
            }
            foreach (var fire in _fires)
            {
                fire.Glow = Mathf.MoveTowards(fire.Glow, fire.Burns ? 1 : 0, Time.unscaledDeltaTime / KindleSeconds);
                fire.Light.enabled = fire.Glow > 0;
                // Slow, and each in its own time.
                var flicker = Mathf.PerlinNoise(Time.time * 1.7f, fire.Shelter % 97 * 7.3f);
                fire.Light.intensity = fire.Strength * fire.Glow * (0.8f + 0.4f * flicker);
            }
        }

        void Choose()
        {
            _near.Clear();
            var eye = view.transform.position;
            if (!client.Store.Status.IsDaylight)
                foreach (var id in client.Tracks.Beds.Occupied)
                {
                    if (!client.Store.Entities.TryGetValue(id, out var shelter)) continue;
                    var away = Vector3.Distance(eye, landscape.OnSurface(shelter.X, shelter.Y));
                    if (away < Within) _near.Add((away, id));
                }
            _near.Sort((a, b) => a.Away.CompareTo(b.Away));
            if (_near.Count > Most) _near.RemoveRange(Most, _near.Count - Most);
            foreach (var fire in _fires)
            {
                var at = fire.Burns || fire.Glow > 0 ? _near.FindIndex(n => n.Id == fire.Shelter) : -1;
                fire.Burns = at >= 0;
                if (at >= 0) _near.RemoveAt(at);
            }
            foreach (var (_, id) in _near)
                foreach (var fire in _fires)
                {
                    if (fire.Burns || fire.Glow > 0) continue;
                    Kindle(fire, id);
                    break;
                }
        }

        void Kindle(Fire fire, long id)
        {
            var shelter = client.Store.Entities[id];
            var body = (StructureBody)shelter.Record.Body;
            var heights = landscape.Heights;
            var turn = StructureLayout.TurnOf(body, id, (east, north) => heights.At(shelter.X + TileSpace.ToTiles(east), shelter.Y + TileSpace.ToTiles(north)));
            var way = Quaternion.Euler(0, turn * Mathf.Rad2Deg, 0);
            var middle = landscape.OnSurface(shelter.X, shelter.Y);
            var floor = props.FloorAt(middle) ?? middle.y;
            (fire.Shelter, fire.Burns) = (id, true);
            var light = fire.Light;
            if (body.Kind == "lean_to")
            {
                var hearth = middle + way * new Vector3(0, 0, -2.1f);
                light.type = LightType.Point;
                light.range = 7;
                fire.Strength = 1.5f;
                light.transform.position = new Vector3(hearth.x, Mathf.Max(landscape.SurfaceAt(hearth.x, hearth.z), floor - 0.6f) + 0.45f, hearth.z);
            }
            else
            {
                // From the back of the hut over the sleepers and out of the door.
                var back = middle + way * new Vector3(0, 0, 1.3f);
                light.type = LightType.Spot;
                light.range = 9;
                light.spotAngle = 62;
                light.innerSpotAngle = 12;
                fire.Strength = 4;
                light.transform.SetPositionAndRotation(new Vector3(back.x, floor + 1.45f, back.z), way * Quaternion.Euler(22, 180, 0));
            }
        }
    }
}
