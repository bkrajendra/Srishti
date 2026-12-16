using System.Collections.Generic;
using Srishti.Core.Landscape;
using Srishti.Core.Props;
using Srishti.Core.Protocol;
using Srishti.Core.World;
using UnityEngine;

namespace Srishti.Runtime.World
{
    /// <summary>Tells the ground and the grass where people have worn the land bare around their buildings.</summary>
    public sealed class TroddenView : MonoBehaviour
    {
        static readonly int Trodden = Shader.PropertyToID("_Trodden");
        /// <summary>One over the world's size in metres; 0 while there is no map.</summary>
        static readonly int Scale = Shader.PropertyToID("_TroddenScale");

        [SerializeField] WorldClient client;
        [SerializeField] LandscapeView landscape;

        TroddenMap _map;
        Texture2D _texture;
        bool _changed;

        void OnEnable()
        {
            landscape.Built += OnBuilt;
            client.Store.SnapshotApplied += OnSnapshot;
            client.Store.Spawned += OnEntity;
            client.Store.Despawned += OnEntity;
            if (landscape.Ready) OnBuilt();
        }

        void OnDisable()
        {
            landscape.Built -= OnBuilt;
            client.Store.SnapshotApplied -= OnSnapshot;
            client.Store.Spawned -= OnEntity;
            client.Store.Despawned -= OnEntity;
            Shader.SetGlobalVector(Scale, Vector4.zero);
            Destroy(_texture);
            _map = null;
        }

        void OnBuilt()
        {
            _map = new TroddenMap(landscape.Grid.Width, landscape.Grid.Height);
            Destroy(_texture);
            _texture = new Texture2D(_map.Width, _map.Height, TextureFormat.R8, true, true) { name = "Trodden", wrapMode = TextureWrapMode.Clamp, filterMode = FilterMode.Trilinear };
            _changed = true;
        }

        void OnSnapshot() => _changed = true;
        void OnEntity(WorldEntity entity) => _changed |= entity.Record.Body is StructureBody;

        void Update()
        {
            if (!_changed || _map == null) return;
            _changed = false;
            _map.Draw(Places());
            _texture.SetPixelData(_map.Shares, 0);
            _texture.Apply(true);
            Shader.SetGlobalTexture(Trodden, _texture);
            Shader.SetGlobalVector(Scale, new Vector4(1 / TileSpace.ToMetres(landscape.Grid.Width), 1 / TileSpace.ToMetres(landscape.Grid.Height)));
        }

        IEnumerable<(float, float, float)> Places()
        {
            foreach (var entity in client.Store.Entities.Values)
                if (entity.Record.Body is StructureBody structure) yield return (entity.X, entity.Y, StructureLayout.Trodden(structure));
        }
    }
}
