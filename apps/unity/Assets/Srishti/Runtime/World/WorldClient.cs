using System;
using Srishti.Core.Net;
using Srishti.Core.World;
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

        [Tooltip("Where the host runs. The -srishti-host command line option overrides it.")]
        [SerializeField] string host = "ws://" + HostAddress.Default;

        WorldStream _stream;

        public WorldStore Store { get; } = new();
        public ConnectionState Connection { get; private set; } = new();
        public event Action<ConnectionState> ConnectionChanged;

        void Start()
        {
            var args = Environment.GetCommandLineArgs();
            var at = Array.IndexOf(args, HostArgument);
            Connect(at >= 0 && at + 1 < args.Length ? args[at + 1] : host);
        }

        /// <summary>Leaves the current host, if any, for another.</summary>
        public void Connect(string address)
        {
            _stream?.Dispose();
            _stream = null;
            if (!HostAddress.TryParse(address, out var parsed))
            {
                Debug.LogError($"Not a host address: {address}", this);
                return;
            }
            _stream = new WorldStream(parsed.Stream);
            _stream.Start();
        }

        void Update() => _stream?.Drain(ApplyBudget, Store.Apply, OnConnection);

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
