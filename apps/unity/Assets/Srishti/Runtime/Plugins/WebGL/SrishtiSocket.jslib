// The browser's WebSocket for the Unity client (Runtime/Net/BrowserSocket.cs asks from frame to frame).
mergeInto(LibraryManager.library, {
  $srishtiSockets: { all: {}, next: 1, most: 4000, encoder: null },

  SrishtiSocketOpen__deps: ['$srishtiSockets'],
  SrishtiSocketOpen: function (url) {
    var id = srishtiSockets.next++;
    // state: 0 opening, 1 open, 2 closed
    var one = srishtiSockets.all[id] = { state: 0, reason: '', inbox: [], link: null };
    if (!srishtiSockets.encoder) srishtiSockets.encoder = new TextEncoder();
    try {
      one.link = new WebSocket(UTF8ToString(url));
    } catch (e) {
      one.state = 2;
      one.reason = String(e && e.message || e);
      return id;
    }
    one.link.onopen = function () { one.state = 1; };
    one.link.onmessage = function (e) {
      if (one.state === 2 || typeof e.data !== 'string') return;
      one.inbox.push(srishtiSockets.encoder.encode(e.data));
      if (one.inbox.length <= srishtiSockets.most) return;
      // The page stood still in the background. A new connection begins with the world as it is now.
      one.inbox = [];
      one.state = 2;
      one.reason = 'the page was in the background';
      one.link.close();
    };
    one.link.onclose = function (e) {
      if (one.state === 2) return;
      // A browser does not say why a connection could not be made.
      one.reason = e.reason || (one.state === 0 ? 'the host did not accept the connection' : e.code === 1006 ? 'connection lost' : 'code ' + e.code);
      one.state = 2;
    };
    return id;
  },

  SrishtiSocketState__deps: ['$srishtiSockets'],
  SrishtiSocketState: function (id) {
    var one = srishtiSockets.all[id];
    return one ? one.state : 2;
  },

  // Bytes of the next message, or -1 when there is none.
  SrishtiSocketNext__deps: ['$srishtiSockets'],
  SrishtiSocketNext: function (id) {
    var one = srishtiSockets.all[id];
    return one && one.inbox.length ? one.inbox[0].length : -1;
  },

  SrishtiSocketTake__deps: ['$srishtiSockets'],
  SrishtiSocketTake: function (id, into) {
    HEAPU8.set(srishtiSockets.all[id].inbox.shift(), into);
  },

  SrishtiSocketSend__deps: ['$srishtiSockets'],
  SrishtiSocketSend: function (id, text) {
    var one = srishtiSockets.all[id];
    if (one && one.state === 1) one.link.send(UTF8ToString(text));
  },

  SrishtiSocketReason__deps: ['$srishtiSockets'],
  SrishtiSocketReason: function (id) {
    var one = srishtiSockets.all[id];
    var text = one ? one.reason : '';
    var size = lengthBytesUTF8(text) + 1;
    var at = _malloc(size);
    stringToUTF8(text, at, size);
    return at;
  },

  SrishtiSocketClose__deps: ['$srishtiSockets'],
  SrishtiSocketClose: function (id) {
    var one = srishtiSockets.all[id];
    if (!one) return;
    delete srishtiSockets.all[id];
    one.state = 2;
    one.inbox = [];
    if (one.link) one.link.close(1000, 'observer closed');
  },
});
