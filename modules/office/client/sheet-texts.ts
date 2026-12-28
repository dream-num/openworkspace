import type * as SheetTextEnglishModule from "./sheet-text/en-US.ts";
import { starterTexts } from "./starter-texts.ts";

export type SheetTexts = typeof SheetTextEnglishModule.default;
export const loadSheetTexts = starterTexts<SheetTexts>((locale) => import(`./sheet-text/${locale}.ts`));
