using System;
using System.Collections.Generic;
using System.Threading;
using Srishti.Core.Landscape;
using Srishti.Core.Protocol;
using Srishti.Runtime.Net;
using UnityEngine;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// The stream tells of a building only when it is begun, finished, ruined or harvested. This asks the
    /// host, one at a time, how far the building sites and crops around the camera have come since.
    /// </summary>
    public sealed class StructureWatch : MonoBehaviour
    {
        const float EverySeconds = 0.25f;
        /// <summary>One building is asked about no more often than this.</summary>
        const float RestSeconds = 5;
        /// <summary>Metres from the camera within which a difference can be seen.</summary>
        const float Reach = 600;

        [SerializeField] WorldClient client;
        [SerializeField] Camera view;

        readonly Dictionary<long, float> _asked = new();

        void OnEnable()
        {
            _asked.Clear();
            Watch(destroyCancellationToken);
        }

        async void Watch(CancellationToken stop)
        {
            try
            {
                while (isActiveAndEnabled)
                {
                    await Awaitable.WaitForSecondsAsync(EverySeconds, stop);
                    if (!client.Store.HasWorld || !(Next() is long id)) continue;
                    _asked[id] = Time.realtimeSinceStartup;
                    try
                    {
                        client.Store.Refresh(await client.Api.Entity(id, stop));
                    }
                    catch (HostApiException)
                    {
                        // Gone, or the host is away: the stream will tell.
                    }
                }
            }
            catch (OperationCanceledException) { }
        }

        /// <summary>The building that was asked about longest ago.</summary>
        long? Next()
        {
            var eye = view.transform.position;
            long? next = null;
            var oldest = Time.realtimeSinceStartup - RestSeconds;
            foreach (var entity in client.Store.Entities.Values)
            {
                if (entity.Record.Body is not StructureBody structure || structure.Complete && structure.Crop == null) continue;
                float dx = TileSpace.ToMetres(entity.X) - eye.x, dz = TileSpace.ToMetres(entity.Y) - eye.z;
                if (dx * dx + dz * dz > Reach * Reach) continue;
                var asked = _asked.TryGetValue(entity.Id, out var at) ? at : float.MinValue;
                if (asked > oldest) continue;
                oldest = asked;
                next = entity.Id;
            }
            return next;
        }
    }
}
