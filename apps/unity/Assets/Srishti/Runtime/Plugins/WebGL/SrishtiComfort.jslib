// What the browser says of its user's wishes (Runtime/View/Comfort.cs).
mergeInto(LibraryManager.library, {
  SrishtiLessMotion: function () {
    return window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 1 : 0;
  },
  SrishtiByTouch: function () {
    return window.matchMedia && window.matchMedia('(pointer: coarse)').matches ? 1 : 0;
  },
});
