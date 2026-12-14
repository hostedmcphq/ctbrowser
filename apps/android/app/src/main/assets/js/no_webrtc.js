// Block WebRTC (docs/decisions/2026-12-07-setelan-via.md §5.4): a document-start script in every
// frame. It removes the API from this window and from each same-origin frame the page makes (an
// empty iframe gets no script of its own), right after the frame is put in the page or reached.
(function () {
  'use strict';
  var NAMES = ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel',
    'RTCSessionDescription', 'RTCIceCandidate'];
  var done = typeof WeakSet === 'function' ? new WeakSet() : null;

  function frames(w) {
    var list;
    try { list = w.frames; } catch (e) { return; }
    for (var i = 0; i < list.length; i++) clean(list[i]);
  }
  function after(proto, name, w) {
    var orig = proto && proto[name];
    if (typeof orig !== 'function') return;
    proto[name] = function () {
      var r = orig.apply(this, arguments);
      frames(w);
      return r;
    };
  }
  function accessor(proto, name, w, onGet) {
    var d = proto && Object.getOwnPropertyDescriptor(proto, name);
    if (!d || !d.configurable) return;
    Object.defineProperty(proto, name, {
      configurable: true,
      enumerable: d.enumerable,
      get: d.get && function () {
        var v = d.get.call(this);
        if (onGet) clean(name === 'contentDocument' ? v && v.defaultView : v);
        return v;
      },
      set: d.set && function (v) {
        d.set.call(this, v);
        frames(w);
      }
    });
  }
  function clean(w) {
    try {
      if (!w || (done && done.has(w))) return;
      if (done) done.add(w);
      for (var i = 0; i < NAMES.length; i++) {
        try { delete w[NAMES[i]]; } catch (e) {}
      }
      var N = w.Node && w.Node.prototype, E = w.Element && w.Element.prototype;
      ['appendChild', 'insertBefore', 'replaceChild'].forEach(function (n) { after(N, n, w); });
      ['append', 'prepend', 'after', 'before', 'replaceWith', 'insertAdjacentElement', 'insertAdjacentHTML']
        .forEach(function (n) { after(E, n, w); });
      ['write', 'writeln'].forEach(function (n) { after(w.Document && w.Document.prototype, n, w); });
      accessor(E, 'innerHTML', w, false);
      accessor(E, 'outerHTML', w, false);
      ['HTMLIFrameElement', 'HTMLFrameElement', 'HTMLObjectElement'].forEach(function (t) {
        var p = w[t] && w[t].prototype;
        accessor(p, 'contentWindow', w, true);
        accessor(p, 'contentDocument', w, true);
      });
      frames(w);
    } catch (e) {}
  }
  clean(window);
})();
