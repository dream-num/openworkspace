// The client's own script in the workspace's page. On a Mac it runs in a world of its own, elsewhere in the page's, before
// the page's scripts. The client fills in what the script is given.
(() => {
  "use strict";
  // WebView2 runs the script in every frame. It is the page's alone, and leaves a frame before it looks at anything else.
  if (window.top !== window) return;
  const given = GIVEN;
  if (location.origin !== given.origin) return;
  // The client hears a message only behind the view's own word. Both functions are the engine's, whatever the page puts
  // in their place later, and the word stays out of what is made into JSON, which asks its objects how they are written.
  const { stringify } = JSON;
  const handlers = window.webkit?.messageHandlers;
  const channel = handlers?.client ?? handlers?.ipc ?? window.chrome?.webview;
  const post = channel?.postMessage.bind(channel);
  const say = (message) => post?.(`${given.word}${stringify(message)}`);

  // How the page starts, before the account's own choice arrives: without a flash of another language or mode.
  const keep = (key, value) => {
    try {
      localStorage.setItem(key, value);
    } catch {
      /* A page without storage only starts in its defaults. */
    }
  };
  const MODE = "ow.interface.theme";
  const mode = (dark) => (dark ? "dark" : "light");
  keep("open-workspace:locale", given.language);
  keep(MODE, mode(given.dark));
  // The client's own mode, whatever the system's is: a private WebView2 tells its pages the system's and no other. The
  // page hears it as from another of its tabs.
  globalThis.openWorkspaceMode = (dark) => {
    keep(MODE, mode(dark));
    window.dispatchEvent(new StorageEvent("storage", { key: MODE, newValue: mode(dark) }));
  };

  // The page has one place in the client. What it opens beside its own places is the client's to open. A place that
  // ends with a slash is what lies under it, and not the place itself.
  const own = (hash) =>
    given.places.some((place) =>
      place.endsWith("/")
        ? hash.length > place.length + 2 && hash.startsWith(`#/${place}`)
        : hash === `#/${place}` || hash.startsWith(`#/${place}/`) || hash.startsWith(`#/${place}?`),
    );
  let at = location.hash;
  window.addEventListener(
    "hashchange",
    (event) => {
      const next = location.hash;
      if (next === at) return;
      if (own(next)) {
        at = next;
        say({ kind: "place", value: next });
        return;
      }
      event.stopImmediatePropagation();
      history.replaceState(history.state, "", at);
      say({ kind: "open", value: next });
    },
    true,
  );

  let title;
  let color;
  let looking = false;
  const look = () => {
    looking = false;
    if (document.title !== title) {
      title = document.title;
      say({ kind: "title", value: title.slice(0, 500) });
    }
    if (!document.body) return;
    const clear = "rgba(0, 0, 0, 0)";
    let now = getComputedStyle(document.body).backgroundColor;
    if (now === clear) now = getComputedStyle(document.documentElement).backgroundColor;
    if (now !== clear && now !== color) {
      color = now;
      say({ kind: "color", value: color });
    }
  };
  const soon = () => {
    if (looking) return;
    looking = true;
    setTimeout(look, 60);
  };
  const watch = () => {
    const observer = new MutationObserver(soon);
    observer.observe(document.head, { childList: true, subtree: true, characterData: true });
    observer.observe(document.documentElement, { attributes: true });
    if (document.body) observer.observe(document.body, { attributes: true });
    look();
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch);
  else watch();
  window.addEventListener("load", soon);

  // Leave editing keys with the document, even when a native menu also lists them.
  const shortcuts = new Set(given.shortcuts);
  let altAlone = false;
  window.addEventListener(
    "keydown",
    (event) => {
      if (!event.isTrusted) return;
      altAlone = given.windows && event.key === "Alt" && !event.repeat && !event.ctrlKey && !event.shiftKey;
      if (event.isComposing || event.shiftKey || event.key === "Alt") return;
      const key = event.key.toLowerCase().replace(/^arrow/, "");
      const binding =
        (event.ctrlKey ? "ctrl-" : "") + (event.altKey ? "alt-" : "") + (event.metaKey ? "cmd-" : "") + key;
      if (!shortcuts.has(binding)) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (!event.repeat) say({ kind: "shortcut", value: binding });
    },
    true,
  );
  if (given.windows) {
    window.addEventListener("blur", () => {
      altAlone = false;
    });
    window.addEventListener(
      "keyup",
      (event) => {
        if (altAlone && event.isTrusted && event.key === "Alt") {
          altAlone = false;
          say({ kind: "shortcut", value: "alt" });
        }
      },
      true,
    );
  }

  // An input method's last word reaches a page only at the end in WebKit, and as one more update before it in the
  // engines the editors are written for: without that update their server keeps the letters it was composed from.
  if (given.webkit) {
    let composed = "";
    window.addEventListener(
      "compositionupdate",
      (event) => {
        composed = event.data;
      },
      true,
    );
    window.addEventListener(
      "compositionend",
      (event) => {
        if (event.data && event.data !== composed) {
          event.target.dispatchEvent(
            new CompositionEvent("compositionupdate", { data: event.data, bubbles: true, composed: true }),
          );
        }
        composed = "";
      },
      true,
    );
  }

  // The page is told before it starts where it is: it then leaves calls, notices and talking to the client. Where the
  // client draws the frame around an editor too, it is told so, and what the two say of it goes through the page's own
  // window (platform/core/src/editor-chrome.ts).
  const mark = () => {
    document.documentElement.dataset.client = "desktop";
    if (given.frame) document.documentElement.dataset.editorChrome = given.frame;
  };
  if (document.documentElement) mark();
  else
    new MutationObserver((_, seen) => {
      if (document.documentElement) {
        mark();
        seen.disconnect();
      }
    }).observe(document, { childList: true });
  if (given.frame) {
    window.addEventListener("message", (event) => {
      if (event.source !== window || event.origin !== given.origin) return;
      const value = event.data?.openWorkspaceEditor;
      if (value) say({ kind: "editor", value });
    });
  }

  // The client shows what stands here until the page has drawn what it was opened for, and a head over it unless the page
  // has one of its own. A page with much to draw says that it is there a while after it has begun.
  if (given.until) {
    // A local viewer has no network fallback. A failed entry script can leave an empty body.
    const failed = () => say({ kind: "previewfailed" });
    if (given.local) {
      window.addEventListener(
        "error",
        (event) => {
          if (event.target instanceof HTMLScriptElement) failed();
        },
        true,
      );
    }
    let looks = false;
    let previewHost;
    let previewError;
    let heads;
    let since = Date.now();
    let before = [];
    // A page that does not know a new file yet says for a moment that there is none.
    let said = new WeakMap();
    const stands = (one) => {
      if (!given.doubts || !one.matches(given.doubts)) return true;
      if (!said.has(one)) {
        said.set(one, Date.now());
        setTimeout(look, 1010);
      }
      return Date.now() - said.get(one) >= 1000;
    };
    const look = () => {
      looks = false;
      if (given.local && document.querySelector("main[data-state=error]")) return failed();
      // Drive can draw the file's header even when it could not reach Office Exchange.
      if (given.drivePreview) {
        // The host mounts only after Drive has the original, even on slow downloads.
        const host = document.querySelector(".dv-office-host");
        if (host && host !== previewHost) say({ kind: "previewstarted" });
        previewHost = host;
        const error = document.querySelector(".dv-office-error");
        if (error && error !== previewError) failed();
        previewError = error;
      }
      // One outline gives way to the document, and not to another outline. A page that keeps its own too long shows it.
      const waits = given.waits && Date.now() - since < 5000 && document.querySelector(given.waits);
      const drawn = () =>
        !waits && [...document.querySelectorAll(given.until)].some((one) => !before.includes(one) && stands(one));
      if (heads === undefined && !drawn()) return;
      before = [];
      const now = Boolean(given.heads && document.querySelector(given.heads));
      if (now === heads) return;
      const first = heads === undefined;
      heads = now;
      let told = false;
      const tell = () => {
        if (!told) say({ kind: "drawn", heads: now });
        told = true;
      };
      if (!first) return tell();
      // Two pictures later it is seen. Where nobody looks, there are no pictures.
      requestAnimationFrame(() => requestAnimationFrame(tell));
      setTimeout(tell, 250);
    };
    // A slow network may bring what the page is made of for longer than that. As long as more of it comes, there is time.
    let began = since;
    const comes = (list) => {
      const now = Date.now();
      if (heads !== undefined || now - since < 1000 || now - began > 60000) return;
      if (!list.getEntries().some((one) => /\.(js|css)$/.test(one.name))) return;
      since = now;
      if (given.waits) setTimeout(look, 5100);
      say({ kind: "coming" });
    };
    new PerformanceObserver(comes).observe({ type: "resource" });
    const seen = new MutationObserver(() => {
      if (looks) return;
      looks = true;
      setTimeout(look, heads === undefined ? 20 : 250);
    });
    seen.observe(document, {
      childList: true,
      subtree: true,
      ...(given.local && { attributes: true, attributeFilter: ["data-state"] }),
    });
    if (given.waits) setTimeout(look, 5100);
    // The client shows another file in this page, where it draws the frame. What stands here is the file before.
    if (given.frame)
      globalThis.openWorkspaceTurn = (to) => {
        before = [...document.querySelectorAll(given.until)];
        said = new WeakMap();
        heads = undefined;
        since = began = Date.now();
        setTimeout(look, 5100);
        given.places = to.places;
        location.replace(to.hash);
      };
  }

  // The page and its editors have the client's main color. An organization's own, which the page writes on the root,
  // goes before it.
  const accent = new CSSStyleSheet();
  const paints = (shades) => accent.replaceSync(`:root:root { ${shades} }`);
  paints(given.accent);
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, accent];
  globalThis.openWorkspaceAccent = (shades) => {
    paints(shades);
    window.dispatchEvent(new Event("ow-tokens"));
  };

  // What the client shows itself is not shown twice. A sheet of this kind is not the page's to allow.
  if (given.hides.length) {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(`${given.hides.join(",")} { display: none !important; }`);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  }

  // What is only to be looked at scrolls, and hears of no press and no key. This is the first to hear them.
  if (given.still) {
    const stop = (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    for (const kind of [
      "pointerdown",
      "pointerup",
      "mousedown",
      "mouseup",
      "click",
      "dblclick",
      "auxclick",
      "contextmenu",
      "touchstart",
      "touchend",
      "keydown",
      "keypress",
      "keyup",
      "beforeinput",
      "compositionstart",
      "paste",
      "cut",
      "drop",
      "dragstart",
    ]) {
      window.addEventListener(kind, stop, { capture: true, passive: false });
    }
    return;
  }

  // An editor gathers what is typed for a moment before it counts it as a change.
  globalThis.openWorkspaceTouched = -1000;
  let touched = -1000;
  const touch = () => {
    globalThis.openWorkspaceTouched = performance.now();
    if (performance.now() - touched < 1000) return;
    touched = performance.now();
    say({ kind: "touched" });
  };
  for (const kind of ["keydown", "pointerdown", "paste", "drop"])
    window.addEventListener(kind, touch, { capture: true, passive: true });
  // So does what the person chooses in a frame that the client draws.
  if (given.frame)
    window.addEventListener("message", (event) => {
      const told = event.source === window && event.data?.openWorkspaceFrame?.do;
      if (told && !["say", "list", "find"].includes(told)) touch();
    });
})();
