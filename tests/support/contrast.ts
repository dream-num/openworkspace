import { expect, type Locator } from "@playwright/test";
import { contrast, TEXT_CONTRAST } from "../../platform/server-core/src/config/brand";

/** Check the rendered colors of a filled button after its hover transition. */
export async function expectReadableHover(button: Locator) {
  await button.hover();
  const [text, fill] = await button.evaluate(async element => {
    const transitions = element.getAnimations().filter(animation => animation instanceof CSSTransition);
    await Promise.allSettled(transitions.map(animation => animation.finished));
    const style = getComputedStyle(element);
    // The packs can return either rgb() or color(srgb ...) after a color mix.
    const context = document.createElement("canvas").getContext("2d")!;
    return [style.color, style.backgroundColor].map(color => {
      context.clearRect(0, 0, 1, 1);
      context.fillStyle = color;
      context.fillRect(0, 0, 1, 1);
      const bytes = context.getImageData(0, 0, 1, 1).data;
      if (bytes[3] !== 255) throw Error("Expected an opaque button color, got " + color);
      return "#" + Array.from(bytes.slice(0, 3), byte => byte.toString(16).padStart(2, "0")).join("");
    });
  });
  expect(contrast(text, fill), text + " on " + fill).toBeGreaterThanOrEqual(TEXT_CONTRAST);
}
