import { themeFromTokens } from "@open-workspace/client-core/theme";
import "@open-workspace/interface-google/tokens.css";
import { createPresetRenderUniver, mountUniverRenderPage } from "@univer-cli/univer-render-page";
import { IUniverInstanceService } from "@univerjs/core";
import { FUniver } from "@univerjs/core/facade";

/*
 * The page the workspace server opens in a headless browser to draw file covers. It is Univer's own render page
 * with its standard composition: the server passes a file's snapshot in and takes a PNG of the first page out.
 * It is built to dist-render/ and never shown to a person.
 */
const container = document.querySelector<HTMLElement>("#app");
if (container === null) throw new Error("#app is required");

await mountUniverRenderPage({
  container,
  async createUniver(context) {
    const univer = await createPresetRenderUniver(context);
    const api = FUniver.newAPI(univer);
    api.setTheme(themeFromTokens(api.getCurrentTheme()));
    // Chromium copies document.title into the PDF /Title metadata during headless printing.
    // Ignore Univer's internal formula/cell editor docs so they do not overwrite the printed unit's title.
    univer
      .__getInjector()
      .get(IUniverInstanceService)
      .unitAdded$.subscribe(({ unit }) => {
        if (unit.getUnitId().startsWith("__INTERNAL_EDITOR__")) return;
        const snapshot = unit.getSnapshot() as { name?: unknown; title?: unknown } | undefined;
        const name =
          typeof snapshot?.name === "string" && snapshot.name.trim()
            ? snapshot.name.trim()
            : typeof snapshot?.title === "string" && snapshot.title.trim()
              ? snapshot.title.trim()
              : "";
        document.title = name || "Document";
      });
    return univer;
  },
});
