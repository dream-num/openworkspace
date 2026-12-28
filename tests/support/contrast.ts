import { expect } from "@playwright/test";
import type { Locator } from "@playwright/test";
import { contrast } from "../../interfaces/tools/tokens.mjs";
import { TEXT_CONTRAST } from "../../platform/server-core/src/config/brand";

// Resolve the actual painted pair, including color-mix() and inherited sidebar tokens.
export async function colors(control: Locator, composite = false, pseudo?: "::placeholder") {
  return control.evaluate(
    async (element, { composite, pseudo }) => {
      const layers = [element];
      if (composite) {
        for (let parent = element.parentElement; parent; parent = parent.parentElement) layers.push(parent);
      }
      const transitions = layers
        .flatMap((layer) => layer.getAnimations())
        .filter((animation) => animation instanceof CSSTransition);
      await Promise.allSettled(transitions.map((animation) => animation.finished));

      // Paint adjacent pixels with and without the glyph. Opacity fades the whole layer, including its fill.
      const canvas = document.createElement("canvas").getContext("2d")!;
      const text = getComputedStyle(element, pseudo);
      canvas.fillStyle = text.color;
      if (pseudo) canvas.globalAlpha = Number(text.opacity);
      canvas.fillRect(0, 0, 1, 1);
      canvas.globalAlpha = 1;
      for (const layer of layers) {
        const style = getComputedStyle(layer);
        canvas.globalCompositeOperation = "destination-over";
        canvas.fillStyle = style.backgroundColor;
        if (composite) canvas.fillRect(0, 0, 2, 1);
        else canvas.fillRect(1, 0, 1, 1);
        if (style.opacity !== "1") {
          canvas.globalCompositeOperation = "destination-in";
          canvas.fillStyle = "rgba(0, 0, 0, " + style.opacity + ")";
          canvas.fillRect(0, 0, 2, 1);
        }
      }
      const sample = (x: number) => {
        const [r, g, b, a] = canvas.getImageData(x, 0, 1, 1).data;
        return { components: [r / 255, g / 255, b / 255], alpha: a / 255 };
      };
      return { ink: sample(0), fill: sample(1) };
    },
    { composite, pseudo },
  );
}

export async function expectContrast(control: Locator, minimum = TEXT_CONTRAST, pseudo?: "::placeholder") {
  const { ink, fill } = await colors(control, true, pseudo);
  expect(fill.alpha).toBe(1);
  expect(contrast(ink, fill), control.toString()).toBeGreaterThanOrEqual(minimum);
}

/** Check the rendered colors of a filled button after its hover transition. */
export async function expectReadableHover(button: Locator) {
  await button.hover();
  const { ink, fill } = await colors(button);
  expect(ink.alpha).toBe(1);
  expect(fill.alpha).toBe(1);
  expect(contrast(ink, fill), button.toString()).toBeGreaterThanOrEqual(TEXT_CONTRAST);
}
