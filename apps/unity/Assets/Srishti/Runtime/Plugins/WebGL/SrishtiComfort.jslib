// What the browser says of its user's wishes (Runtime/View/Comfort.cs).
mergeInto(LibraryManager.library, {
  SrishtiLessMotion: function () {
    return window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 1 : 0;
  },
  // Of the page, in its own pixels.
  SrishtiPageHeight: function () {
    return Module.canvas ? Module.canvas.clientHeight : window.innerHeight;
  },
  SrishtiByTouch: function () {
    return window.matchMedia && window.matchMedia('(pointer: coarse)').matches ? 1 : 0;
  },
});
