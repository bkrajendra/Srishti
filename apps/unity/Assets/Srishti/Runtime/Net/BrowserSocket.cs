#if UNITY_WEBGL && !UNITY_EDITOR
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using Srishti.Core;
using Srishti.Core.Net;
using UnityEngine;

namespace Srishti.Runtime.Net
{
    /// <summary>The browser's own WebSocket (Plugins/WebGL/SrishtiSocket.jslib): .NET's does not work in a web page.</summary>
    sealed class BrowserSocket : IStreamSocket
    {
        const int Opening = 0, Closed = 2;

        [DllImport("__Internal")] static extern int SrishtiSocketOpen(string url);
        [DllImport("__Internal")] static extern int SrishtiSocketState(int id);
        [DllImport("__Internal")] static extern int SrishtiSocketNext(int id);
        [DllImport("__Internal")] static extern void SrishtiSocketTake(int id, byte[] into);
        [DllImport("__Internal")] static extern void SrishtiSocketSend(int id, string text);
        [DllImport("__Internal")] static extern string SrishtiSocketReason(int id);
        [DllImport("__Internal")] static extern void SrishtiSocketClose(int id);

        int _id;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        static void Register() => WorldStream.NewSocket = () => new BrowserSocket();

        public string CloseReason { get; private set; } = "connection lost";

        public async Task ConnectAsync(Uri uri, CancellationToken cancel)
        {
            _id = SrishtiSocketOpen(uri.AbsoluteUri);
            while (SrishtiSocketState(_id) == Opening) await Work.NextFrame(cancel);
            if (SrishtiSocketState(_id) == Closed) throw new IOException(SrishtiSocketReason(_id));
        }

        public async Task<bool> ReceiveAsync(MemoryStream into, CancellationToken cancel)
        {
            int size;
            while ((size = SrishtiSocketNext(_id)) < 0)
            {
                if (SrishtiSocketState(_id) == Closed)
                {
                    CloseReason = SrishtiSocketReason(_id);
                    return false;
                }
                await Work.NextFrame(cancel);
            }
            into.SetLength(size);
            SrishtiSocketTake(_id, into.GetBuffer());
            into.Position = 0;
            return true;
        }

        public Task SendAsync(string text, CancellationToken cancel)
        {
            SrishtiSocketSend(_id, text);
            return Task.CompletedTask;
        }

        public Task CloseAsync(CancellationToken cancel)
        {
            Dispose();
            return Task.CompletedTask;
        }

        public void Dispose()
        {
            if (_id != 0) SrishtiSocketClose(_id);
            _id = 0;
        }
    }
}
#endif
