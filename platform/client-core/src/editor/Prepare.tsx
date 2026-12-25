import { useEffect } from "react";
import { kindById } from "../apps";
import { useLocale } from "../i18n";
import { loadSkinPart } from "../interface";
import type { Kind } from "../model";

/**
 * `#/prepare?kinds=sheet,doc`: loads what the editors of these kinds are made of and shows nothing. The desktop client
 * calls it where nobody looks (DT5): once for each version of the page, so that the files are on the computer before a
 * person opens one, and in the page it holds ready for the next file. It says on the document's element when it is done.
 * What cannot be loaded is loaded again with the file, which says then what is wrong.
 */
export default function Prepare({ route }: { route: string }) {
  const locale = useLocale();
  useEffect(() => {
    let live = true;
    const kinds = new URLSearchParams(route.split("?")[1]).get("kinds")?.split(",") ?? [];
    const one = async (kind: Kind) => {
      const editor = await kindById(kind)?.editor?.();
      await Promise.all([editor?.prepareLocale?.(locale, true), editor?.prepare?.()]);
    };
    void Promise.allSettled([import("./Editor"), loadSkinPart("editor"), ...kinds.map(one)]).then(() => {
      if (live) document.documentElement.dataset.prepared = kinds.join(" ");
    });
    return () => { live = false; };
  }, [route, locale]);
  return null;
}
