import type * as EnUSModule from "./doc-text-smart/en-US.ts";
import type * as DocTextEnglishModule from "./doc-text/en-US.ts";
import { starterTexts } from "./starter-texts.ts";

export type DocTexts = typeof DocTextEnglishModule.default;
export type SmartDocTexts = typeof EnUSModule.default;

export const loadDocTexts = starterTexts<DocTexts>((locale) => import(`./doc-text/${locale}.ts`));
export const loadSmartDocTexts = starterTexts<SmartDocTexts>((locale) => import(`./doc-text-smart/${locale}.ts`));
