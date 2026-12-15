using System;
using System.IO;
using System.Net.WebSockets;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Srishti.Core.Net
{
    /// <summary>The part of a WebSocket the stream needs, so tests can stand in for the network.</summary>
    public interface IStreamSocket : IDisposable
    {
        Task ConnectAsync(Uri uri, CancellationToken cancel);
        /// <summary>Puts the next whole text message into <paramref name="into"/>; false once the host has closed.</summary>
        Task<bool> ReceiveAsync(MemoryStream into, CancellationToken cancel);
        /// <summary>Never called again before the last call has finished.</summary>
        Task SendAsync(string text, CancellationToken cancel);
        Task CloseAsync(CancellationToken cancel);
        /// <summary>Why the host closed, when it said.</summary>
        string CloseReason { get; }
    }

    public sealed class ClientStreamSocket : IStreamSocket
    {
        readonly ClientWebSocket _socket = new();
        readonly byte[] _buffer = new byte[64 * 1024];

        public string CloseReason =>
            !string.IsNullOrEmpty(_socket.CloseStatusDescription) ? _socket.CloseStatusDescription
            : _socket.CloseStatus is WebSocketCloseStatus status ? $"code {(int)status}"
            : "connection lost";

        public Task ConnectAsync(Uri uri, CancellationToken cancel) => _socket.ConnectAsync(uri, cancel);

        public async Task<bool> ReceiveAsync(MemoryStream into, CancellationToken cancel)
        {
            into.SetLength(0);
            while (true)
            {
                var part = await _socket.ReceiveAsync(new ArraySegment<byte>(_buffer), cancel).ConfigureAwait(false);
                if (part.MessageType == WebSocketMessageType.Close) return false;
                into.Write(_buffer, 0, part.Count);
                if (!part.EndOfMessage) continue;
                into.Position = 0;
                return true;
            }
        }

        public Task SendAsync(string text, CancellationToken cancel) =>
            _socket.SendAsync(new ArraySegment<byte>(Encoding.UTF8.GetBytes(text)), WebSocketMessageType.Text, true, cancel);

        public Task CloseAsync(CancellationToken cancel) =>
            _socket.State == WebSocketState.Open || _socket.State == WebSocketState.CloseReceived
                ? _socket.CloseOutputAsync(WebSocketCloseStatus.NormalClosure, "observer closed", cancel)
                : Task.CompletedTask;

        public void Dispose() => _socket.Dispose();
    }
}
