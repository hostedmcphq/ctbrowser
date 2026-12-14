// Sound blocked for this site (Site settings, docs/03 §6.9). macOS only: WebKit has no public
// mute for a web view there, so this document-start script in every frame keeps each media
// element muted and each audio context suspended. Linux and Windows mute the view itself.
(function () {
  'use strict';
  var proto = window.HTMLMediaElement && HTMLMediaElement.prototype;
  if (!proto) return;
  var muted = Object.getOwnPropertyDescriptor(proto, 'muted');
  function quiet(el) {
    try {
      if (muted && muted.set) muted.set.call(el, true);
      else el.muted = true;
    } catch (e) {}
  }
  // The page's own `muted = false` mutes again, also on an element that is in no document.
  if (muted && muted.set && muted.configurable) {
    Object.defineProperty(proto, 'muted', {
      get: muted.get,
      set: function () { muted.set.call(this, true); },
      configurable: true,
      enumerable: muted.enumerable
    });
  }
  var play = proto.play;
  proto.play = function () {
    quiet(this);
    return play.apply(this, arguments);
  };
  // Elements that start by themselves (autoplay) never call play().
  ['play', 'playing', 'loadedmetadata', 'volumechange'].forEach(function (name) {
    document.addEventListener(name, function (e) {
      var el = e.target;
      if (el && (el.tagName === 'VIDEO' || el.tagName === 'AUDIO') && !el.muted) quiet(el);
    }, true);
  });
  // Web Audio: a context the page makes stays suspended.
  ['AudioContext', 'webkitAudioContext'].forEach(function (name) {
    var Context = window[name];
    if (!Context || !Context.prototype || typeof Proxy !== 'function') return;
    Context.prototype.resume = function () { return Promise.resolve(); };
    window[name] = new Proxy(Context, {
      construct: function (target, args) {
        var made = Reflect.construct(target, args);
        try { made.suspend(); } catch (e) {}
        return made;
      }
    });
  });
})();
