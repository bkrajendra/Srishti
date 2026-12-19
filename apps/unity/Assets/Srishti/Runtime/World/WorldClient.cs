using System;
using Srishti.Core.Net;
using Srishti.Core.View;
using Srishti.Core.World;
using Srishti.Runtime.Net;
using UnityEngine;

namespace Srishti.Runtime.World
{
    /// <summary>
    /// Connects to a host and keeps <see cref="Store"/> in step with it. The stream receives and parses in
    /// the background; messages are applied here, on the main thread, a few milliseconds per frame.
    /// </summary>
    [DefaultExecutionOrder(-100)]
    public sealed class WorldClient : MonoBehaviour
    {
        const string HostArgument = "-srishti-host";
        static readonly TimeSpan ApplyBudget = TimeSpan.FromMilliseconds(4);

        [Tooltip("Where the host runs. A host saved in the settings and the -srishti-host command line option override it.")]
        [SerializeField] string host = "ws://" + HostAddress.Default;

        WorldStream _stream;
        ViewArea? _view;

        public WorldStore Store { get; } = new();
        /// <summary>Where people and animals are drawn at this moment.</summary>
        public MoverTracks Tracks { get; private set; }
        /// <summary>Single calls to the current host.</summary>
        public HostApi Api { get; private set; }
        public ConnectionState Connection { get; private set; } = new();
        public event Action<ConnectionState> ConnectionChanged;

        void Awake() => Tracks = new MoverTracks(Store);

        void Start()
        {
            var args = Environment.GetCommandLineArgs();
            var at = Array.IndexOf(args, HostArgument);
            Connect(at >= 0 && at + 1 < args.Length ? args[at + 1] : SavedHost.Address ?? WebPage.Host ?? host);
        }

        /// <summary>The host as it was asked for; null before that.</summary>
        public string Address { get; private set; }

        /// <summary>The address makes sense, so there is something to try.</summary>
        public bool HasAddress { get; private set; }
        /// <summary>Another host was chosen; its world is on its way.</summary>
        public event Action Leaving;

        /// <summary>Leaves the current host, if any, for another.</summary>
        public void Connect(string address)
        {
            _stream?.Dispose();
            _stream = null;
            Address = address;
            Connection = new ConnectionState();
            HasAddress = HostAddress.TryParse(address, out _);
            Leaving?.Invoke();
            if (!HostAddress.TryParse(address, out var parsed))
            {
                Debug.LogError($"Not a host address: {address}", this);
                return;
            }
            Api = new HostApi(parsed) { AdminToken = SavedHost.Token(parsed) };
            _stream = new WorldStream(parsed.Stream);
            if (_view is { } view) SetView(view);
            _stream.Start();
        }

        /// <summary>Asks the host for movement in this part of the map only. The stream sends at most one a second.</summary>
        public void SetView(ViewArea area)
        {
            _view = area;
            _stream?.SetView(area.X0, area.Y0, area.X1, area.Y1);
        }

        void Update()
        {
            Tracks.SetTime(Time.realtimeSinceStartupAsDouble * 1000);
            _stream?.Drain(ApplyBudget, Store.Apply, OnConnection);
        }

        void OnDestroy() => _stream?.Dispose();

        void OnConnection(ConnectionState state)
        {
            Connection = state;
            if (state.Phase == ConnectionPhase.Incompatible || state.Phase == ConnectionPhase.Disconnected && state.Attempt == 1)
                Debug.LogWarning($"Not connected to the host: {state.Reason}", this);
            ConnectionChanged?.Invoke(state);
        }
    }
}
