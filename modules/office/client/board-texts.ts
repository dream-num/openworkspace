import type * as BoardTextEnglishModule from "./board-text/en-US.ts";
import { starterTexts } from "./starter-texts.ts";

export type BoardTexts = typeof BoardTextEnglishModule.default;
export const loadBoardTexts = starterTexts<BoardTexts>((locale) => import(`./board-text/${locale}.ts`));
