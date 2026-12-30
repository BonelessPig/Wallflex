// Runs in every page and frame the player opens, before the page's own
// scripts. It sets the volume of whatever plays, and asks the player to
// fill the screen with a website's video.
(() => {
  "use strict";
  /** The player's own page, whose embedded player already fills it. */
  const OWN = "https://player.wallflex";
  /** How long after a video starts the page's own volume is overruled. */
  const SETTLE_MS = 8000;
  /** How often to look for a video that should fill the screen. */
  const LOOK_MS = 1000;
  /** How long a page gets to start its video by itself. */
  const START_MS = 3000;
  /** Smallest video worth filling the screen with, in page pixels. */
  const MIN_WIDTH = 200;
  /** How much bigger than its video a site's player may be. */
  const SNUG = 1.15;
  /** How often to try again when full screen left the video small. */
  const RETRIES = 3;
  /** YouTube's own full-screen button. */
  const SITE_BUTTON = ".html5-video-player .ytp-fullscreen-button";
  const top = window === window.top;
  const host = top ? window.chrome?.webview : null;
  const started = new WeakMap();
  let volume = null;

  const media = () => [...document.querySelectorAll("video, audio")];

  function apply(player) {
    if (volume === null) return;
    if (Math.abs(player.volume - volume) > 0.005) player.volume = volume;
    if (player.muted !== (volume === 0)) player.muted = volume === 0;
  }

  function setVolume(value) {
    volume = Math.min(1, Math.max(0, value));
    media().forEach(apply);
    for (let i = 0; i < window.frames.length; i++) {
      window.frames[i].postMessage({ wallflexVolume: volume }, "*");
    }
  }

  // Media events don't bubble, but they can be captured.
  for (const early of ["loadedmetadata", "play"]) {
    document.addEventListener(early, (e) => apply(e.target), true);
  }
  document.addEventListener("playing", (e) => {
    if (!started.has(e.target)) started.set(e.target, Date.now());
    apply(e.target);
  }, true);
  document.addEventListener("volumechange", (e) => {
    const since = started.get(e.target);
    if (since === undefined || Date.now() - since < SETTLE_MS) apply(e.target);
  }, true);

  window.addEventListener("message", (e) => {
    const data = e.data;
    if (!data || typeof data !== "object") return;
    if (typeof data.wallflexVolume === "number" && !top && e.source === parent) {
      setVolume(data.wallflexVolume);
    } else if (data.wallflexAsk && volume !== null) {
      e.source?.postMessage({ wallflexVolume: volume }, "*");
    } else if (data.wallflexVideo) {
      const frame = [...document.querySelectorAll("iframe")]
        .find((f) => f.contentWindow === e.source);
      if (frame) framed = frame;
    } else if ("wallflexProgress" in data) {
      // Not an advert's, beside a video of the page's own.
      const ours = [...document.querySelectorAll("iframe")]
        .some((f) => f.contentWindow === e.source);
      if (ours && !media().length) report(data.wallflexProgress);
    }
  });
  let framed = null;
  if (!top) parent.postMessage({ wallflexAsk: true }, "*");
  host?.addEventListener("message", (e) => {
    if (typeof e.data?.wallflexVolume === "number") setVolume(e.data.wallflexVolume);
  });
  host?.postMessage("volume");

  /** How much of the main video here has played, in thousandths; null if
   *  it's live or there's none, undefined during YouTube's adverts. */
  function progress() {
    if (isShelf()) return null;
    if (document.querySelector(".html5-video-player.ad-showing")) return undefined;
    const v = mainVideo(false) || media()[0];
    if (!v || !Number.isFinite(v.duration) || v.duration <= 0) return null;
    return Math.round(1000 * Math.min(1, v.currentTime / v.duration));
  }

  /** Passes it up to the player, when it has changed. */
  let reported;
  function report(value) {
    if (value === undefined || value === reported) return;
    if (value !== null && !(Number.isInteger(value) && value >= 0 && value <= 1000)) return;
    reported = value;
    if (top) host?.postMessage(`progress ${value ?? "none"}`);
    else parent.postMessage({ wallflexProgress: value }, "*");
  }
  setInterval(() => {
    // A page whose video is in a frame hears from the frame.
    if (media().length) report(progress());
  }, LOOK_MS);

  /** Whether this page is for choosing a video: YouTube's plays previews
   *  there, which shouldn't fill the screen. */
  const isShelf = () => location.host === "www.youtube.com"
    && !/^\/(watch|shorts|live|embed)\b/.test(location.pathname);

  /** The biggest video here (that's playing), if it's big enough to matter. */
  function mainVideo(playing = true) {
    let best = null, most = 0;
    for (const v of document.querySelectorAll("video")) {
      const box = v.getBoundingClientRect();
      if (box.width < MIN_WIDTH || playing && (v.paused || v.readyState < 2)) continue;
      if (box.width * box.height > most) [best, most] = [v, box.width * box.height];
    }
    return best;
  }

  /** The site's player around `video`, so its buttons come along. */
  function playerOf(video) {
    const box = video.getBoundingClientRect();
    let found = video;
    for (let e = video.parentElement; e && e !== document.body; e = e.parentElement) {
      const b = e.getBoundingClientRect();
      if (b.width > box.width * SNUG || b.height > box.height * SNUG) break;
      if (b.width >= box.width && b.height >= box.height) found = e;
    }
    return found;
  }

  if (!top) {
    setInterval(() => {
      if (mainVideo()) parent.postMessage({ wallflexVideo: true }, "*");
    }, LOOK_MS);
    return;
  }
  if (!host) return;

  /** How long a new channel's logo takes to fade. */
  const CARD_FADE_MS = 500;
  let card = null;

  /** Covers the page with a channel's logo and name for `hold` ms. It's
   *  made of plain elements, since sites may refuse pictures and styles
   *  from elsewhere. */
  function showCard({ shapes, letter, title }, hold) {
    if (!document.documentElement) {
      requestAnimationFrame(() => showCard({ shapes, letter, title }, hold));
      return;
    }
    card?.remove();
    const NS = "http://www.w3.org/2000/svg";
    const make = (name, attributes, text = "") => {
      const e = document.createElementNS(NS, name);
      for (const [key, value] of Object.entries(attributes)) e.setAttribute(key, value);
      e.textContent = text;
      return e;
    };
    const font = { "text-anchor": "middle", fill: "#fff",
      "font-family": "Bahnschrift, sans-serif" };
    const svg = make("svg", { viewBox: "-3.2 -1.6 6.4 3.6", width: "100%", height: "100%" });
    svg.append(...shapes.map((shape) => make("polygon", shape)));
    if (letter) svg.append(make("text", { ...font, y: 0.4, "font-size": 1.1 }, letter));
    const name = make("text", { ...font, y: 1.6, "font-size": 0.4 }, title);
    svg.append(name);
    const box = document.createElement("div");
    // On top of everything, a video in full screen too.
    box.popover = "manual";
    for (const [key, value] of Object.entries({ position: "fixed", inset: "0",
      width: "100vw", height: "100vh", "max-width": "none", "max-height": "none",
      margin: "0", padding: "0", border: "0", overflow: "hidden", background: "#000",
      display: "block", "z-index": "2147483647", "pointer-events": "none" })) {
      box.style.setProperty(key, value, "important");
    }
    box.append(svg);
    document.documentElement.append(box);
    raise(box);
    const width = name.getComputedTextLength();
    if (width > 6) name.setAttribute("font-size", 0.4 * 6 / width);
    card = box;
    box.animate([{ opacity: 1 }, { opacity: 0 }],
      { duration: CARD_FADE_MS, delay: hold, fill: "forwards" })
      .finished.then(() => box.remove(), () => {});
  }

  /** Puts `box` above whatever went full screen last. */
  function raise(box) {
    try {
      if (box.matches(":popover-open")) box.hidePopover();
      box.showPopover();
    } catch { /* It's only covered by a full-screen video. */ }
  }
  document.addEventListener("fullscreenchange", () => {
    if (card?.isConnected) raise(card);
  });
  Object.defineProperty(window, "wallflexCard", { value: showCard });
  host.postMessage("card");

  if (location.origin === OWN) return;

  // Going full screen needs a click, which only the player can vouch
  // for: it calls this back. Leaving it by hand is respected until the
  // page changes.
  let left = null, filled = false, target = null;
  /** The video whose style was changed to fill the screen, and its own. */
  let grown = null, plain = "";
  document.addEventListener("fullscreenchange", () => {
    if (document.fullscreenElement) filled = true;
    else if (filled) {
      [left, filled] = [location.href, false];
      if (grown) grown.style.cssText = plain;
      grown = null;
    }
  });

  // Some sites wait for a click on their play button. Turning on the TV
  // was that click, so start the main video, once for each page.
  let page = null, since = 0, begun = false, retries = 0;
  function begin() {
    if (page !== location.href) {
      [page, since, begun, retries] = [location.href, Date.now(), false, 0];
    }
    if (begun) return;
    if (mainVideo()) begun = true;
    else if (Date.now() - since > START_MS) {
      const video = mainVideo(false);
      if (!video) return;
      begun = true;
      video.play().catch(() => {}); // Then it does need a click.
    }
  }

  /** Whether a site's own button went full screen but left the video
   *  small, as YouTube's does while its page is still being made. */
  function isSmall() {
    const video = document.querySelector(SITE_BUTTON) && mainVideo();
    if (!video || !document.fullscreenElement) return false;
    const box = video.getBoundingClientRect();
    return box.width < 0.9 * innerWidth && box.height < 0.9 * innerHeight;
  }

  // Nothing can be typed here, behind the icons: Wallflex has a box for it.
  document.addEventListener("click", (e) => {
    if (location.host !== "www.youtube.com" || !e.isTrusted) return;
    const search = "input[name=search_query], #search-button-narrow, yt-searchbox";
    if (!e.composedPath().some((n) => n instanceof Element && n.matches(search))) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    host.postMessage("search");
  }, true);

  setInterval(() => {
    if (page !== location.href) left = null;
    if (isShelf()) return;
    begin();
    if (retries < RETRIES && isSmall()) {
      retries++;
      filled = false; // Not left by hand: the next look tries again.
      document.exitFullscreen().catch(() => {});
      return;
    }
    if (document.fullscreenElement || left === location.href) return;
    target = mainVideo() || (framed?.isConnected ? framed : null);
    if (target) host.postMessage("fill");
  }, LOOK_MS);
  Object.defineProperty(window, "wallflexFill", { value: async () => {
    const video = target;
    if (!video || document.fullscreenElement) return;
    // YouTube leaves full screen again unless its own button was used.
    const button = document.querySelector(SITE_BUTTON);
    if (button) {
      button.click();
      return;
    }
    await (video.tagName === "VIDEO" ? playerOf(video) : video).requestFullscreen();
    if (video.tagName !== "VIDEO") return;
    // Most sites resize their video themselves; help those that don't.
    setTimeout(() => {
      if (!document.fullscreenElement) return;
      const box = video.getBoundingClientRect();
      const scale = (width, height) => Math.min(
        width / (video.videoWidth || 16), height / (video.videoHeight || 9));
      if (scale(box.width, box.height) >= 0.97 * scale(innerWidth, innerHeight)) return;
      [grown, plain] = [video, video.style.cssText];
      for (const [name, value] of Object.entries({ position: "fixed", inset: "0",
        width: "100vw", height: "100vh", transform: "none", "object-fit": "contain" })) {
        video.style.setProperty(name, value, "important");
      }
    }, 700);
  } });
})();
