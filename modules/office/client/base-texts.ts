import type * as BaseTextEnglishModule from "./base-text/en-US.ts";
import { starterTexts } from "./starter-texts.ts";

export type BaseTexts = typeof BaseTextEnglishModule.default;
export const loadBaseTexts = starterTexts<BaseTexts>((locale) => import(`./base-text/${locale}.ts`));
