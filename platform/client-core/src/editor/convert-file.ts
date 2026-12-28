import { formFactor } from "../formFactor";
import { getLocale } from "../i18n";
import type { WorkspaceFile } from "../model";
import type { EditorModule, EditorSession } from "./session";

/** A preview or a product home has no running editor to supply the converter. */
export async function convertFile(product: EditorModule, entry: WorkspaceFile, source: File) {
  const host = document.createElement("div");
  host.className = "univer-mount dv-office-converter";
  host.style.position = "fixed";
  host.style.inset = "-9999px";
  host.style.width = "800px";
  host.style.height = "600px";
  host.style.pointerEvents = "none";
  host.style.opacity = "0";
  host.setAttribute("aria-hidden", "true");
  document.body.appendChild(host);
  let converter: EditorSession | undefined;
  try {
    converter = await product.mount(host, entry, undefined, { locale: getLocale(), formFactor: formFactor() });
    return await converter.exchange?.importFile?.(source);
  } finally {
    try {
      converter?.dispose();
    } catch {
      /* Best-effort cleanup of the temporary converter. */
    }
    host.remove();
  }
}
