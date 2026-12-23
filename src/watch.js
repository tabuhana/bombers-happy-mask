// Runs before a game's own code: says when it first drew, how evenly its frames come, and when the mouse is at its top.
(() => {
  if (window !== window.top) return;
  const bridge = window.chrome.webview;
  const next = window.requestAnimationFrame.bind(window);
  let last = 0;
  let long = 0;
  let gaps = [];
  const step = (now) => {
    if (last) {
      gaps.push(now - last);
      long += now - last;
    }
    last = now;
    if (long >= 2000) {
      gaps.sort((a, b) => a - b);
      const at = (share) => gaps[Math.floor((gaps.length - 1) * share)].toFixed(1);
      bridge.postMessage(`bombers:pace ${(gaps.length * 1000 / long).toFixed(0)} a second, middle ${at(0.5)} ms, 95% within ${at(0.95)}, longest ${at(1)}`);
      gaps = [];
      long = 0;
    }
    next(step);
  };
  const TOP = 8;
  let atTop = false;
  const look = (event) => {
    const now = event.clientY < TOP && !event.buttons && !document.pointerLockElement;
    if (now && !atTop) bridge.postMessage('bombers:top');
    atTop = now;
  };
  addEventListener('pointermove', look, true);
  addEventListener('pointerout', (event) => {
    if (event.relatedTarget) return;
    look(event);
    if (atTop) bridge.postMessage('bombers:over-top');
    atTop = false;
  }, true);
  document.addEventListener('visibilitychange', () => { last = 0; });
  addEventListener('load', () => next(() => next(() => {
    bridge.postMessage('bombers:drew');
    next(step);
  })));
})();
