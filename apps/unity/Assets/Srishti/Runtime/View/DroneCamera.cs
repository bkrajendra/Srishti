using System;
using System.Runtime.InteropServices;
using System.Threading;
using Srishti.Core.Landscape;
using Srishti.Core.Tour;
using Srishti.Core.View;
using Srishti.Runtime.World;
using UnityEngine;

namespace Srishti.Runtime.View
{
    /// <summary>
    /// Flies the camera on a tour of the world (<see cref="DroneTour"/>) for as long as it is let. What it has
    /// to know of the land is worked out when the first tour of that land begins; until then it waits where it is.
    /// </summary>
    public sealed class DroneCamera : IDisposable
    {
        readonly WorldClient _client;
        readonly LandscapeView _land;
        readonly Camera _view;
        readonly float _usual;
        TourScene _scene;
        CancellationTokenSource _preparing;
        DroneTour _tour;

        public DroneCamera(WorldClient client, LandscapeView land, Camera view) => (_client, _land, _view, _usual) = (client, land, view, view.fieldOfView);

        public bool IsOn { get; private set; }
        /// <summary>What to name on screen now, or null.</summary>
        public Shot Caption => _tour is { ShowsCaption: true } ? _tour.Shot : null;

        /// <summary>The part of the map in which the host tells of movement.</summary>
        public ViewArea? Known { get; set; }

        public void Start()
        {
            if (IsOn) return;
            IsOn = true;
            StayAwake(true);
            if (_scene?.Heights == _land.Heights) TakeOff();
            else Prepare();
        }

        public void Stop()
        {
            if (!IsOn) return;
            IsOn = false;
            StayAwake(false);
            _preparing?.Cancel();
            _tour?.Dispose();
            _tour = null;
            if (_view != null) _view.fieldOfView = _usual;
        }

        public void Dispose() => Stop();

        async void Prepare()
        {
            _preparing?.Cancel();
            var stop = (_preparing = new CancellationTokenSource()).Token;
            var (grid, heights, seed) = (_land.Grid, _land.Heights, _land.Seed);
            try
            {
                var floor = await FlightFloor.Build(grid, heights, seed, stop);
                await Awaitable.MainThreadAsync();
                if (stop.IsCancellationRequested) return;
                _scene = new TourScene { Grid = grid, Heights = heights, Floor = floor, Store = _client.Store, Tracks = _client.Tracks };
                TakeOff();
            }
            catch (OperationCanceledException) { }
            catch (Exception e)
            {
                Debug.LogException(e);
            }
        }

        void TakeOff()
        {
            var at = _view.transform.position;
            var angles = _view.transform.eulerAngles;
            _tour = new DroneTour(_scene, Environment.TickCount, new System.Numerics.Vector3(at.x, at.y, at.z), angles.y, Mathf.DeltaAngle(0, angles.x));
        }

        /// <summary>Call every frame while it is on.</summary>
        public void Advance(float seconds)
        {
            if (_tour == null) return;
            _scene.Known = Known;
            var pose = _tour.Advance(seconds);
            var ahead = pose.LookAt - pose.Eye;
            _view.fieldOfView = _tour.FieldOfView;
            _view.transform.SetPositionAndRotation(new Vector3(pose.Eye.X, pose.Eye.Y, pose.Eye.Z), Quaternion.LookRotation(new Vector3(ahead.X, ahead.Y, ahead.Z)));
        }

#if UNITY_STANDALONE_WIN && !UNITY_EDITOR
        const uint Continuous = 0x80000000, SystemRequired = 1, DisplayRequired = 2;

        [DllImport("kernel32.dll")] static extern uint SetThreadExecutionState(uint state);

        /// <summary>Nobody touches the computer on a tour, which would put it to sleep.</summary>
        static void StayAwake(bool awake) => SetThreadExecutionState(awake ? Continuous | SystemRequired | DisplayRequired : Continuous);
#else
        static void StayAwake(bool awake) => Screen.sleepTimeout = awake ? SleepTimeout.NeverSleep : SleepTimeout.SystemSetting;
#endif
    }
}
