// For a page that was made for Wallpaper Engine: the few things it is used to asking for. Nothing here comes from this PC.
(() => {
  "use strict";
  if (window.top !== window) return;
  const set = SET_TO;
  let hears;
  const tell = () => {
    try { hears?.applyGeneralProperties?.({ fps: 30 }); } catch (error) { console.error(error); }
    try { hears?.applyUserProperties?.(set); } catch (error) { console.error(error); }
  };
  Object.defineProperty(window, "wallpaperPropertyListener", {
    configurable: true,
    get: () => hears,
    set(it) { hears = it; if (document.readyState === "complete") setTimeout(tell); },
  });
  window.addEventListener("load", () => setTimeout(tell));
  // It is as quiet as it can be: 64 tones for each ear.
  window.wallpaperRegisterAudioListener = hears => setTimeout(() => hears(new Array(128).fill(0)));
  for (const what of ["Status", "Properties", "Thumbnail", "Playback", "Timeline"]) window[`wallpaperRegisterMedia${what}Listener`] = () => {};
  window.wallpaperMediaIntegration = { PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2, PLAYBACK_STOPPED: 0 };
  window.wallpaperRequestRandomFileForProperty = () => {};
})();
