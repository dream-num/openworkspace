const EDGE = 12;
const INSET = 3;
const MIN_THUMB = 28;
const IDLE_MS = 800;

type Pointer = Pick<PointerEvent, "clientX" | "clientY">;

interface Drag {
  id: number;
  element: HTMLElement;
  vertical: boolean;
  start: number;
  offset: number;
  scale: number;
}

// Use the same boundary for painting and hit testing. A field can sit under its parent's thumb.
function managed(target: EventTarget | null): target is Element {
  return (
    target instanceof Element && getComputedStyle(target).getPropertyValue("--ow-overlay-scrollbar").trim() === "on"
  );
}

// The browser still owns wheel chaining, touch momentum, keys, anchoring and scrolling focus into view.
function measure(element: HTMLElement, pointer?: Pointer, hovering = false) {
  const width = element.clientWidth,
    height = element.clientHeight;
  if (width <= EDGE + 2 * INSET || height <= EDGE + 2 * INSET) return;
  const rangeX = element.scrollWidth - width,
    rangeY = element.scrollHeight - height;
  if (rangeX <= 0 && rangeY <= 0) return;
  const root = element === document.scrollingElement;
  const rect = element.getBoundingClientRect();
  const x = root ? 0 : rect.left + element.clientLeft;
  const y = root ? 0 : rect.top + element.clientTop;
  const inside =
    pointer &&
    pointer.clientX >= x &&
    pointer.clientX <= x + width &&
    pointer.clientY >= y &&
    pointer.clientY <= y + height;
  const bottom = !!inside && y + height - pointer.clientY <= EDGE;
  const left = !!inside && pointer.clientX - x <= EDGE;
  const right = !!inside && x + width - pointer.clientX <= EDGE;
  if (hovering && !bottom && !left && !right) return;
  const style = getComputedStyle(element);
  if (style.scrollbarWidth !== "none") return;
  const scrollable = (value: string) => value === "auto" || value === "scroll" || (root && value === "visible");
  const vertical = rangeY > 0 && scrollable(style.overflowY);
  const horizontal = rangeX > 0 && scrollable(style.overflowX);
  if (!vertical && !horizontal) return;
  const rtl = style.direction === "rtl";
  const nearY = vertical && (rtl ? left : right);
  const nearX = horizontal && bottom;
  return { element, style, width, height, x, y, rtl, vertical, horizontal, nearY, nearX, rangeX, rangeY };
}

type Port = NonNullable<ReturnType<typeof measure>>;

function draw(thumb: HTMLElement, port: Port, vertical: boolean, drag?: Drag) {
  const { element, width, height, x, y, rtl } = port;
  const hot = drag ? drag.vertical === vertical : vertical ? port.nearY : port.nearX;
  // Leave the resize handle of a resizable pane reachable.
  const cross = port.style.resize !== "none" || (vertical ? port.horizontal : port.vertical);
  const extent = vertical ? height : width;
  const range = vertical ? port.rangeY : port.rangeX;
  const track = extent - 2 * INSET - (cross ? EDGE : 0);
  const length = Math.min(track - 1, Math.max(MIN_THUMB, (track * extent) / (extent + range)));
  const scale = range / (track - length);
  // A horizontal RTL scrollLeft goes from zero at the right edge to -range at the left.
  const position = vertical ? element.scrollTop : element.scrollLeft + (rtl ? range : 0);
  const offset = INSET + Math.max(0, Math.min(range, position)) / scale;
  const left = vertical ? (rtl ? 0 : width - EDGE) : offset + (cross && rtl ? EDGE : 0);
  const top = vertical ? offset : height - EDGE;
  // A tinted navigation rail can have a different foreground from the page in the same theme.
  thumb.style.backgroundColor = port.style.getPropertyValue(
    hot ? "--ow-color-scrollbar-thumb-hover" : "--ow-color-scrollbar-thumb",
  );
  thumb.style.transform = `translate(${x + left}px, ${y + top}px)`;
  thumb.style.width = `${vertical ? EDGE : length}px`;
  thumb.style.height = `${vertical ? length : EDGE}px`;
  thumb.toggleAttribute("data-active", hot);
  if (!thumb.dataset.state) thumb.dataset.state = "visible";
  return scale;
}

function attach() {
  const controller = new AbortController();
  const capture = { capture: true, signal: controller.signal };
  const root = document.documentElement;
  function createThumb(axis: "x" | "y") {
    const thumb = document.createElement("div");
    thumb.className = "ow-scroll-thumb";
    thumb.dataset.axis = axis;
    thumb.setAttribute("aria-hidden", "true");
    document.body.append(thumb);
    return thumb;
  }
  const vertical = createThumb("y"),
    horizontal = createThumb("x");
  let active: Port | undefined;
  let pointer: Pointer | undefined;
  let drag: Drag | undefined;
  let scaleX = 0,
    scaleY = 0;
  let timer = 0,
    frame = 0,
    contentFrame = 0;

  function hide() {
    clearTimeout(timer);
    resize.disconnect();
    appearance.disconnect();
    content.disconnect();
    cancelAnimationFrame(contentFrame);
    active = undefined;
    delete vertical.dataset.state;
    delete horizontal.dataset.state;
    if (vertical.parentNode !== document.body) document.body.append(vertical, horizontal);
  }

  function show(port: Port, refreshing = false) {
    if (port.element !== active?.element) {
      // Browser top layers paint above every z-index in the body. Keep both thumbs with their pane.
      const layer = port.element.closest(":is(:modal, :popover-open, :fullscreen)") ?? document.body;
      if (vertical.parentNode !== layer) layer.append(vertical, horizontal);
      resize.disconnect();
      resize.observe(port.element);
      // A fixed-height list can gain or lose rows without resizing its viewport.
      content.disconnect();
      content.observe(port.element, { subtree: true, childList: true, attributeFilter: ["hidden", "open"] });
      appearance.observe(root, { attributeFilter: ["data-theme", "data-palette", "dir"] });
    }
    active = port;
    if (port.vertical) scaleY = draw(vertical, port, true, drag);
    else delete vertical.dataset.state;
    if (port.horizontal) scaleX = draw(horizontal, port, false, drag);
    else delete horizontal.dataset.state;
    const idle = !drag && !port.nearX && !port.nearY;
    // Incoming messages must not keep an idle thumb on screen.
    if (refreshing && idle && timer) return;
    clearTimeout(timer);
    timer = idle ? window.setTimeout(hide, IDLE_MS) : 0;
  }

  function refresh() {
    if (!active) return;
    const port = managed(active.element) && measure(active.element, pointer);
    if (port) show(port, true);
    else hide();
  }
  const resize = new ResizeObserver(refresh);
  const appearance = new MutationObserver(refresh);
  const content = new MutationObserver(() => {
    cancelAnimationFrame(contentFrame);
    contentFrame = requestAnimationFrame(refresh);
  });

  function hover(target: EventTarget | null) {
    for (let node = managed(target) ? target : null; node; node = node.parentElement) {
      if (!(node instanceof HTMLElement)) continue;
      const port = measure(node, pointer, true);
      if (port && (port.nearY || port.nearX)) return show(port);
    }
    if (active?.nearY || active?.nearX) hide();
  }

  document.addEventListener(
    "scroll",
    (event) => {
      const target = event.target === document ? root : event.target;
      if (!(target instanceof HTMLElement) || (drag && target !== drag.element) || !managed(target)) return;
      const port = measure(target, pointer);
      if (port) show(port);
    },
    { ...capture, passive: true },
  );
  document.addEventListener(
    "pointermove",
    (event) => {
      if (event.pointerType === "touch") return;
      pointer = { clientX: event.clientX, clientY: event.clientY };
      if (drag) {
        if (drag.id !== event.pointerId) return;
        const delta = (drag.vertical ? event.clientY : event.clientX) - drag.start;
        const value = drag.offset + delta * drag.scale;
        if (drag.vertical) drag.element.scrollTop = value;
        else drag.element.scrollLeft = value;
      } else if (!event.buttons) {
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(() => hover(event.target));
      }
    },
    capture,
  );
  // The paint layer lets wheel events through. Capture just a press on the visible thumb so dragging
  // across a link neither follows it nor changes the selection or the current keyboard focus.
  document.addEventListener(
    "pointerdown",
    (event) => {
      if (event.pointerType === "touch") {
        pointer = undefined;
        return;
      }
      if (!active || drag || event.button !== 0) return;
      if (!managed(event.target) || !active.element.contains(event.target)) return;
      const thumb = [vertical, horizontal].find((part) => {
        if (!part.dataset.state) return false;
        const rect = part.getBoundingClientRect();
        return (
          event.clientX >= rect.left &&
          event.clientX <= rect.right &&
          event.clientY >= rect.top &&
          event.clientY <= rect.bottom
        );
      });
      if (!thumb) return;
      event.preventDefault();
      event.stopPropagation();
      cancelAnimationFrame(frame);
      clearTimeout(timer);
      const element = active.element;
      const down = thumb === vertical;
      drag = {
        id: event.pointerId,
        element,
        vertical: down,
        start: down ? event.clientY : event.clientX,
        offset: down ? element.scrollTop : element.scrollLeft,
        scale: down ? scaleY : scaleX,
      };
      thumb.setPointerCapture(event.pointerId);
    },
    capture,
  );
  document.addEventListener(
    "lostpointercapture",
    (event) => {
      if (drag?.id !== event.pointerId) return;
      drag = undefined;
      hide();
      hover(document.elementFromPoint(event.clientX, event.clientY));
    },
    capture,
  );
  function leave() {
    pointer = undefined;
    cancelAnimationFrame(frame);
    if (!drag) hide();
  }
  root.addEventListener("pointerleave", leave, { signal: controller.signal });
  window.addEventListener("blur", leave, { signal: controller.signal });
  return () => {
    controller.abort();
    cancelAnimationFrame(frame);
    hide();
    vertical.remove();
    horizontal.remove();
  };
}

export function installScrollbars() {
  const media = matchMedia("(forced-colors: active)");
  document.documentElement.classList.add("ow-scrollbars");
  let detach: (() => void) | undefined;
  function update() {
    detach?.();
    detach = media.matches ? undefined : attach();
  }
  update();
  media.addEventListener("change", update);
  return () => {
    media.removeEventListener("change", update);
    detach?.();
    document.documentElement.classList.remove("ow-scrollbars");
  };
}
