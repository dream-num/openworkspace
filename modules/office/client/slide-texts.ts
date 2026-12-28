import type * as SlideTextEnglishModule from "./slide-text/en-US.ts";
import { starterTexts } from "./starter-texts.ts";

export type SlideTexts = typeof SlideTextEnglishModule.default;
export const loadSlideTexts = starterTexts<SlideTexts>((locale) => import(`./slide-text/${locale}.ts`));
