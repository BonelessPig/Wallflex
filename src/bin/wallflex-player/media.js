// Runs in every page and frame the player opens, before the page's own
// scripts. It sets the volume of whatever plays, and asks the player to
// fill the screen with a website's video.
(() => {
  "use strict";
  /** The player's own page, whose embedded player already fills it. */
  const OWN = "https://player.wallflex";
  /** Its page that shows the PC's camera: nothing there to wind or time. */
  const isCamera = location.href === `${OWN}/camera`;
  /** How long after a click on a site's own volume control its changes
   *  count; any other change by the page is undone. */
  const CLICK_MS = 1500;
  /** Changes undone at once each second, for a page that insists; after
   *  that, only the next look undoes them. */
  const UNDO_MAX = 20;
  /** How long a stream that was clicked gets to open its page. */
  const PICK_MS = 5000;
  /** A click on one of these is on a volume control. */
  const VOLUME_CONTROL = ["class", "aria-label", "title", "data-a-target", "data-testid"];
  /** How far up from what was clicked to look for one. */
  const CONTROL_DEPTH = 6;
  /** How often to tell what's playing, even if nothing changed. */
  const TELL_MS = 5000;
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
  /** How fast a tape winds, and how often it's moved winding back. */
  const WIND_RATE = 4, WIND_BACK_MS = 250;
  /** Seconds to skip when there's no next video, and how far in "the one
   *  before" is the start of this one, as on any player. */
  const SKIP_S = 10, RESTART_S = 5;
  /** Following another player: how far apart (in seconds) is close enough,
   *  how far it takes a jump to catch up, and how much faster or slower to
   *  play until then, per second apart and at most. */
  const SLACK_S = 0.08, JUMP_S = 1.5, NUDGE = 0.3, NUDGE_MAX = 0.1;
  /** YouTube's own full-screen button. */
  const SITE_BUTTON = ".html5-video-player .ytp-fullscreen-button";
  const top = window === window.top;
  const host = top ? window.chrome?.webview : null;
  let volume = null, clicked = -Infinity, undone = 0;
  /** Whether that click was on a mute button, and what unmuting goes back
   *  to: the site may remember a volume that was never the TV's. */
  let muting = false, audible = 0.5;

  /** What this player does while the TVs show the same: "lead" or
   *  "follow", else "alone". */
  let role = "alone";

  /** Whether this is a music service's website. They play through parts
   *  that are never put in the page, and nothing until it's picked. */
  const isMusic = /^((.+\.)?(spotify|soundcloud)\.com|music\.apple\.com)$/
    .test(location.hostname);
  /** The last few players like that, latest first, and how many to keep. */
  let loose = [];
  const LOOSE_MAX = 4;
  /** What the site does for the PC's media keys, by name. */
  const keys = new Map();
  /** Has the site do that, if it can. */
  function key(action, details = {}) {
    const does = keys.get(action);
    if (!does) return false;
    try { does({ action, ...details }); } catch { return false; }
    return true;
  }

  const media = () => [...document.querySelectorAll("video, audio"),
    ...loose.filter((player) => !player.isConnected)];
  /** The one that matters when none is a video to look at. */
  const sound = () => isMusic && media().find((player) => !player.paused) || media()[0];
  /** What listens to them: an event of a player that isn't in the page
   *  never reaches the page. */
  const listeners = [];
  function listen(event, does) {
    listeners.push([event, does]);
    document.addEventListener(event, does, true);
  }
  if (isMusic) {
    const { play } = HTMLMediaElement.prototype;
    HTMLMediaElement.prototype.play = function (...rest) {
      if (!this.isConnected && loose[0] !== this) {
        if (!loose.includes(this)) {
          for (const [event, does] of listeners) this.addEventListener(event, does);
        }
        loose = [this, ...loose.filter((player) => player !== this)].slice(0, LOOSE_MAX);
      }
      return play.apply(this, rest);
    };
    const session = window.MediaSession?.prototype;
    const set = session?.setActionHandler;
    if (set) {
      session.setActionHandler = function (action, does) {
        if (does) keys.set(action, does);
        else keys.delete(action);
        return set.call(this, action, does);
      };
    }
  }

  function apply(player) {
    if (volume === null) return;
    if (isStreams()) {
      hush(player);
      return;
    }
    // Muted, it keeps its volume, for the site's own unmute button.
    if (volume > 0 && Math.abs(player.volume - volume) > 0.005) player.volume = volume;
    if (player.muted !== (volume === 0)) player.muted = volume === 0;
  }

  /** Keeps a stream that YouTube TV starts by itself quiet and still,
   *  unless it was just clicked: its page is on its way then. */
  let hushed = 0, picked = -Infinity;
  function hush(player) {
    if (performance.now() - picked < PICK_MS) return;
    if (!player.muted) player.muted = true;
    if (!player.paused && hushed++ < UNDO_MAX) player.pause();
  }
  if (top) {
    document.addEventListener("click", (e) => {
      if (e.isTrusted) picked = performance.now();
    }, true);
  }

  function setVolume(value, part) {
    if (typeof part === "string" && part !== role) setRole(part);
    volume = Math.min(1, Math.max(0, value));
    if (volume > 0) audible = volume;
    media().forEach(apply);
    for (let i = 0; i < window.frames.length; i++) {
      window.frames[i].postMessage({ wallflexVolume: volume, wallflexRole: role }, "*");
    }
  }

  /** Winding: which way, the video, and the timer that winds it back. */
  let winding = null;
  function stopWinding() {
    if (!winding) return;
    const { v, rate, pitch, timer } = winding;
    winding = null;
    clearInterval(timer);
    v.playbackRate = rate;
    v.preservesPitch = pitch;
  }
  function wind(v, by) {
    stopWinding();
    if (!by) return;
    winding = { v, rate: v.playbackRate, pitch: v.preservesPitch, timer: 0 };
    if (by > 0) {
      v.preservesPitch = false; // It squeaks, as a tape does.
      v.playbackRate = WIND_RATE;
    } else {
      winding.timer = setInterval(() => {
        v.currentTime = Math.max(0, v.currentTime - WIND_RATE * WIND_BACK_MS / 1000);
        if (v.currentTime <= 0) stopWinding();
      }, WIND_BACK_MS);
    }
  }
  // It ran out, or the site went on to something else.
  for (const over of ["ended", "emptied"]) {
    listen(over, (e) => {
      if (e.target === winding?.v) stopWinding();
    });
  }

  /** Clicks YouTube's own button, if there's anything for it to go to: it
   *  may be hidden for lack of room, but then it still works. */
  function press(selector) {
    const button = document.querySelector(selector);
    if (button?.ariaDisabled !== "false") return false;
    button.click();
    return true;
  }

  /** Moves `v` on by so many seconds. */
  function skip(v, by) {
    const end = Number.isFinite(v.duration) ? v.duration : Infinity;
    const to = Math.min(end, Math.max(0, v.currentTime + by));
    if (!key("seekto", { seekTime: to })) v.currentTime = to;
  }

  /** Whether a held record was playing. */
  let grabbed = false;

  /** What a record or tape player's buttons do to `v`. */
  const CONTROLS = {
    resume(v) {
      stopWinding();
      if (v && !v.paused || key("play")) return;
      v?.play().catch(() => {});
    },
    pause(v) {
      stopWinding();
      if (!key("pause")) v?.pause();
    },
    skip,
    step(v, by) {
      stopWinding();
      if (key(by > 0 ? "nexttrack" : "previoustrack") || !v) return;
      if (by > 0) {
        if (!press(".ytp-next-button")) skip(v, SKIP_S);
      } else if (v.currentTime > RESTART_S || !press(".ytp-prev-button")) v.currentTime = 0;
    },
    wind,
    grab(v) {
      stopWinding();
      grabbed = !v.paused;
      v.pause();
    },
    letgo(v, by) {
      skip(v, by / 1000);
      if (grabbed) v.play().catch(() => {});
      grabbed = false;
    },
  };

  /** What a music site can do before it has made its player. */
  const WITHOUT = ["resume", "pause", "step"];

  /** Does what a player's button asks to whatever is on, wherever it is. */
  function control({ name, by }) {
    const v = isShelf() || isCamera ? null : mainVideo(false) || sound();
    const works = v || isMusic && WITHOUT.includes(name);
    if (works && Object.hasOwn(CONTROLS, name)) CONTROLS[name](v, Number(by) || 0);
    for (let i = 0; i < window.frames.length; i++) {
      window.frames[i].postMessage({ wallflexControl: { name, by } }, "*");
    }
  }

  /** What's on here, playing or not. */
  const main = () => isShelf() || isCamera ? null : mainVideo() || mainVideo(false) || sound();
  const inAdvert = () => !!document.querySelector(".html5-video-player.ad-showing");

  /** Tells the players that follow this one where it is; during an advert,
   *  that it waits where it was. */
  let reached = null, advert = null;
  function beat() {
    const v = main();
    if (role === "alone" || !v) return;
    if (inAdvert() !== advert) {
      advert = !advert;
      pass("wallflexAdvert", `advert ${advert ? "on" : "off"}`);
    }
    if (role !== "lead") return;
    if (!advert) reached = Number.isFinite(v.duration) ? Math.round(1000 * v.currentTime) : null;
    const playing = !advert && !v.paused && !v.ended;
    pass("wallflexBeat", `beat ${playing ? "playing" : "stopped"} ${reached ?? "none"} `
      + Math.round(100 * v.playbackRate));
  }
  function pass(kind, what) {
    if (top) host?.postMessage(what);
    else parent.postMessage({ [kind]: what }, "*");
  }
  for (const change of ["play", "pause", "seeked", "ratechange"]) {
    listen(change, () => { if (role === "lead") beat(); });
  }

  /** The speed of the player this one follows. */
  let usual = null;
  function setRole(part) {
    const v = main();
    if (role === "follow" && v && usual) v.playbackRate = usual;
    [role, usual, advert] = [part, null, false];
  }

  /** Goes where the player that leads is. */
  function follow(lead) {
    for (let i = 0; i < window.frames.length; i++) {
      window.frames[i].postMessage({ wallflexFollow: lead }, "*");
    }
    const v = main();
    if (role !== "follow" || !v || inAdvert() || v.seeking) return;
    const { playing } = lead;
    const at = typeof lead.at === "number" ? lead.at / 1000 : null;
    usual = Math.min(16, Math.max(0.1, Number(lead.rate) / 100 || 1));
    const behind = at === null ? 0 : at - v.currentTime;
    if (Math.abs(behind) > (playing ? JUMP_S : SLACK_S)) v.currentTime = at;
    if (playing && v.paused) v.play().catch(() => {});
    else if (!playing && !v.paused) v.pause();
    const near = Math.abs(behind) <= SLACK_S || Math.abs(behind) > JUMP_S;
    const nudge = near ? 0 : Math.min(NUDGE_MAX, Math.max(-NUDGE_MAX, NUDGE * behind));
    const rate = usual * (1 + nudge);
    if (Math.abs(v.playbackRate - rate) > 0.001) v.playbackRate = rate;
  }

  /** The site's own volume control was used: the TV's dial follows. */
  function take(value) {
    if (volume !== null && Math.abs(value - volume) <= 0.005) return;
    volume = value;
    if (value > 0) audible = value;
    if (top) host?.postMessage(`volume ${Math.round(100 * value)}`);
    else parent.postMessage({ wallflexTook: value }, "*");
  }

  document.addEventListener("mousedown", (e) => {
    const path = e.composedPath().filter((n) => n instanceof Element).slice(0, CONTROL_DEPTH);
    const on = (what) => path.some((n) => VOLUME_CONTROL
      .some((name) => what.test(n.getAttribute(name) ?? "")));
    if (!e.isTrusted || !on(/volume|mute/i)) return;
    clicked = performance.now();
    muting = on(/mute/i);
  }, true);

  // Media events don't bubble, but they can be captured.
  for (const early of ["loadedmetadata", "play"]) {
    listen(early, (e) => apply(e.target));
  }
  listen("playing", (e) => apply(e.target));
  // Sites set their own volume again with each video or advert, not just
  // the first.
  listen("volumechange", ({ target }) => {
    if (role !== "follow" && performance.now() - clicked < CLICK_MS) {
      if (target.muted) take(0);
      else if (!muting) take(target.volume);
      else {
        if (volume === 0) take(audible);
        apply(target);
      }
    } else if (undone++ < UNDO_MAX) apply(target);
  });

  window.addEventListener("message", (e) => {
    const data = e.data;
    if (!data || typeof data !== "object") return;
    if (typeof data.wallflexVolume === "number" && !top && e.source === parent) {
      setVolume(data.wallflexVolume, data.wallflexRole);
    } else if (data.wallflexFollow && !top && e.source === parent) {
      follow(data.wallflexFollow);
    } else if (data.wallflexControl && !top && e.source === parent) {
      control(data.wallflexControl);
    } else if (data.wallflexAsk && volume !== null) {
      e.source?.postMessage({ wallflexVolume: volume, wallflexRole: role }, "*");
    } else if (data.wallflexVideo) {
      const frame = [...document.querySelectorAll("iframe")]
        .find((f) => f.contentWindow === e.source);
      if (frame) framed = frame;
    } else if ("wallflexBeat" in data || "wallflexAdvert" in data) {
      const from = [...document.querySelectorAll("iframe")]
        .some((f) => f.contentWindow === e.source);
      if (!from || media().length) return;
      for (const kind of ["wallflexBeat", "wallflexAdvert"]) {
        if (typeof data[kind] === "string") pass(kind, data[kind]);
      }
    } else if ("wallflexTrack" in data || "wallflexTook" in data) {
      const from = [...document.querySelectorAll("iframe")]
        .find((f) => f.contentWindow === e.source);
      if (from && data.wallflexTook >= 0 && data.wallflexTook <= 1) take(data.wallflexTook);
      // Not an advert's, beside a video of the page's own.
      if (from && data.wallflexTrack && !media().length) {
        teller = from;
        tell(data.wallflexTrack);
      }
    }
  });
  let framed = null;
  if (!top) parent.postMessage({ wallflexAsk: true }, "*");
  host?.addEventListener("message", (e) => {
    if (typeof e.data?.wallflexVolume === "number") {
      setVolume(e.data.wallflexVolume, e.data.wallflexRole);
    } else if (e.data?.wallflexFollow) follow(e.data.wallflexFollow);
    else if (e.data?.wallflexControl) control(e.data.wallflexControl);
  });
  host?.postMessage("volume");

  /** Whether the main video here plays, and how much of it has, in
   *  thousandths ("none" if it's live). An advert doesn't count. */
  let played = "none";
  function track() {
    const v = main();
    if (!v) return "stopped none";
    if (!inAdvert()) {
      played = Number.isFinite(v.duration) && v.duration > 0
        ? Math.round(1000 * Math.min(1, v.currentTime / v.duration)) : "none";
    }
    return `${v.paused || v.ended ? "stopped" : "playing"} ${played}`;
  }

  /** Passes it up to the player, when it has changed or it's time. */
  let told = null, toldAt = 0, teller = null;
  function tell(what) {
    if (!/^(playing|stopped) (none|\d{1,4})$/.test(what)) return;
    if (what === told && Date.now() - toldAt < TELL_MS) return;
    [told, toldAt] = [what, Date.now()];
    if (top) host?.postMessage(`track ${what}`);
    else parent.postMessage({ wallflexTrack: what }, "*");
  }
  setInterval(() => {
    undone = hushed = 0;
    if (performance.now() - clicked >= CLICK_MS) media().forEach(apply);
    beat();
    // A page whose video is in a frame hears from the frame.
    if (media().length) tell(track());
    else if (top && !teller?.isConnected) tell("stopped none");
  }, LOOK_MS);

  /** Whether this page is for choosing one of YouTube TV's streams. */
  const isStreams = () => location.host === "tv.youtube.com"
    && !location.pathname.startsWith("/watch/");
  /** Whether this page is for choosing what to watch: YouTube plays
   *  previews there, which shouldn't fill the screen. */
  const isShelf = () => isStreams() || location.host === "www.youtube.com"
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

  // YouTube TV may go on to the last stream by itself. The TV was set to
  // the choice, so go back to that, unless it insists.
  const chose = isStreams();
  function returnToStreams() {
    if (!chose || isStreams() || picked > -Infinity) return false;
    const KEY = "wallflexReturned";
    if (location.host !== "tv.youtube.com" || sessionStorage[KEY]) return false;
    sessionStorage[KEY] = "yes";
    location.replace("/live");
    return true;
  }

  setInterval(() => {
    if (page !== location.href) left = null;
    // A music site's clips aren't what it's for: they'd cover its page.
    if (isMusic || isShelf() || returnToStreams()) return;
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
