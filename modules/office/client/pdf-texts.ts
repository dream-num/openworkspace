import type * as PdfTextEnglishModule from "./pdf-text/en-US.ts";
import { starterTexts } from "./starter-texts.ts";

export type PdfTexts = typeof PdfTextEnglishModule.default;
export const loadPdfTexts = starterTexts<PdfTexts>((locale) => import(`./pdf-text/${locale}.ts`));
