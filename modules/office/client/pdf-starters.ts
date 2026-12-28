import type { IPdfUnitData } from "@univerjs-pro/pdfs";
import { specimen, ratecard, furnish, nocturne, foresee } from "./pdf-business";
import { archive, postmark, orchard, farmfold, imprint } from "./pdf-editions";
import { designweek, identity, facilitate, summer, seasons } from "./pdf-guides";
import { publication } from "./pdf-layout";
import type { Publication } from "./pdf-layout";
import { uplands, bluewater, hirebrief, quarterly, milestones } from "./pdf-reports";
import type { PdfTexts } from "./pdf-texts";

const editions: Record<string, (book: Publication, text: PdfTexts) => void> = {
  uplands,
  bluewater,
  hirebrief,
  quarterly,
  milestones,
  designweek,
  identity,
  facilitate,
  summer,
  seasons,
  archive,
  postmark,
  orchard,
  farmfold,
  imprint,
  specimen,
  ratecard,
  furnish,
  nocturne,
  foresee,
};

export async function preparePdf(initial: IPdfUnitData, id: string, text: PdfTexts, locale: string) {
  if (!Object.hasOwn(editions, id)) return;
  const book = publication(initial, locale);
  editions[id](book, text);
  await book.ready();
}
