/*
 * What a capture leaves on the system clipboard (CHAT-173). A browser's clipboard takes text, HTML and PNG pictures
 * and nothing else, so a picture is copied as itself and any other file as its link; a desktop shell that can put the
 * file itself there says so through `installClipboard`, and no caller changes.
 *
 * Browsers accept a write only inside the click that asked for it. A picture that is still being drawn, or a link that
 * waits for an upload, is therefore handed over as a promise in that same click, which the browser waits for.
 */

export interface ClipboardCapabilities {
  image: boolean;
  file: boolean;
}

export interface WorkspaceClipboard {
  capabilities(): ClipboardCapabilities;
  /** Copies a PNG. Answers whether it was copied; never throws. */
  copyImage(png: Blob | Promise<Blob>): Promise<boolean>;
  /** Copies a file: itself where the shell can, else its link once the link is known. */
  copyFile(file: Blob, link: string | Promise<string>): Promise<boolean>;
}

type Item = new (items: Record<string, Blob | Promise<Blob>>) => unknown;

const webClipboard: WorkspaceClipboard = {
  capabilities: () => ({
    image:
      typeof navigator !== "undefined" &&
      Boolean(navigator.clipboard?.write) &&
      typeof (globalThis as { ClipboardItem?: Item }).ClipboardItem === "function",
    file: false,
  }),
  async copyImage(png) {
    const ClipboardItem = (globalThis as { ClipboardItem?: Item }).ClipboardItem;
    if (typeof navigator === "undefined" || !navigator.clipboard?.write || !ClipboardItem) return false;
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": png }) as ClipboardItem]);
      return true;
    } catch {
      return false;
    }
  },
  async copyFile(_file, link) {
    if (typeof navigator === "undefined" || !navigator.clipboard) return false;
    const ClipboardItem = (globalThis as { ClipboardItem?: Item }).ClipboardItem;
    try {
      if (typeof link === "string") {
        await navigator.clipboard.writeText(link);
      } else if (navigator.clipboard.write && ClipboardItem) {
        const text = link.then((value) => new Blob([value], { type: "text/plain" }));
        await navigator.clipboard.write([new ClipboardItem({ "text/plain": text }) as ClipboardItem]);
      } else {
        await navigator.clipboard.writeText(await link);
      }
      return true;
    } catch {
      return false;
    }
  },
};

let installed: WorkspaceClipboard | undefined;

export const workspaceClipboard = (): WorkspaceClipboard => installed ?? webClipboard;

/** A shell whose clipboard takes files puts its own here (a desktop client, or a test). */
export function installClipboard(clipboard: WorkspaceClipboard | undefined) {
  installed = clipboard;
}

/** Parse inertly. Document editors can leave a selected heading empty in HTML but keep it in plain text. */
export function clipboardTemplate(html: string, plain: string) {
  const template = document.createElement("template");
  if (!html || html.length > 2_000_000) return template;
  template.innerHTML = html;
  if (!template.content.querySelector("p[role=heading][aria-level], p.UniverNormal[data-copy-id]")) return template;

  const paragraphs = Array.from(template.content.querySelectorAll("p"));
  const lines = plain.replace(/\r\n?/g, "\n").split("\n");
  if (lines.length === paragraphs.length + 1 && !lines.at(-1)) lines.pop();
  // Never invent a mapping across partial paragraphs, lists with extra markers or line breaks.
  const aligned =
    paragraphs.length === lines.length &&
    paragraphs.every((p, i) => {
      const text = p.textContent ?? "";
      if (text.trim() === lines[i].trim()) return true;
      if (!p.childNodes.length && p.getAttribute("role") === "heading") return true;
      return p.classList.contains("UniverNormal") && (!!text || !p.childNodes.length) && lines[i].startsWith(text);
    });
  for (const [index, paragraph] of paragraphs.entries()) {
    // Docs can omit every unstyled run, including an entire paragraph in meeting minutes.
    // Append missing words only as text and leave intentionally blank lines alone.
    const text = paragraph.textContent ?? "";
    if (
      aligned &&
      paragraph.classList.contains("UniverNormal") &&
      lines[index].length > text.length &&
      lines[index].startsWith(text)
    ) {
      paragraph.append(lines[index].slice(text.length));
    }
    if (
      paragraph.getAttribute("role") !== "heading" ||
      paragraph.hidden ||
      paragraph.style.display === "none" ||
      paragraph.style.visibility === "hidden"
    )
      continue;
    const level = paragraph.getAttribute("aria-level") ?? "";
    if (!/^[1-6]$/.test(level)) continue;
    const heading = template.content.ownerDocument.createElement("h" + level);
    if (aligned && !paragraph.textContent && !paragraph.childElementCount) {
      heading.textContent = lines[index];
    } else {
      while (paragraph.firstChild) heading.append(paragraph.firstChild);
    }
    paragraph.replaceWith(heading);
  }
  return template;
}

/** Only the synchronous paste event can expose files. Never follow a pasted image's URL. */
export function pastedContent(
  data: DataTransfer,
  limit: number,
  isTextImage = (alt: string) => /\p{Extended_Pictographic}/u.test(alt),
) {
  const plain = data.getData("text/plain").replace(/\r\n?/g, "\n");
  const files = Array.from(data.files);
  if (!files.length) {
    for (const item of data.items) {
      const file = item.kind === "file" && item.getAsFile();
      if (file) files.push(file);
    }
  }
  const html = data.getData("text/html");
  const fragment = clipboardTemplate(html, plain).content;
  const images = Array.from(fragment.querySelectorAll("img")).filter((image) => {
    // The text importer and the attachment picker must agree on inline emoji.
    if (isTextImage(image.alt)) return false;
    for (let node: HTMLElement | null = image; node; node = node.parentElement) {
      if (node.hidden || node.style.display === "none" || node.style.visibility === "hidden") return false;
    }
    return true;
  });
  // Excel and PowerPoint often supply a bitmap rendering of the selected text as well.
  const rendition =
    plain.trim() &&
    !images.length &&
    files.length === 1 &&
    files[0].type === "image/png" &&
    /^(?:image\.png)?$/i.test(files[0].name) &&
    (fragment.querySelector("table") ||
      /urn:schemas-microsoft-com:office|PowerPoint/i.test(html) ||
      plain.includes("\t"))
      ? files.pop()
      : undefined;
  let missing = html.length > 2_000_000;
  let overflow = files.length > limit;
  const provided = files.filter((file) => file.type.startsWith("image/"));
  const seen = new Set<string>();
  for (const image of images) {
    if (overflow) break;
    const src = image.getAttribute("src");
    if (!src || seen.has(src)) continue;
    seen.add(src);
    const inline = /^data:image\/(png|jpeg|gif|webp);base64,([a-z0-9+/=\s]+)$/i.exec(src);
    // A browser may expose a bitmap alongside its HTML representation. A separately named
    // image file is not evidence that an embedded data URL refers to the same picture.
    const match = inline
      ? provided.findIndex((file) => /^(?:image\.png)?$/i.test(file.name) && file.type === "image/png")
      : provided.length
        ? 0
        : -1;
    if (match >= 0) {
      provided.splice(match, 1);
      continue;
    }
    if (!inline) {
      missing = true;
      continue;
    }
    if (files.length >= limit) {
      overflow = true;
      break;
    }
    try {
      const bytes = Uint8Array.from(atob(inline[2]), (char) => char.charCodeAt(0));
      const kind = inline[1].toLowerCase();
      files.push(new File([bytes], "image-" + seen.size + "." + kind, { type: "image/" + kind }));
    } catch {
      missing = true;
    }
  }
  return { plain, fragment, files, rendition, missing, overflow };
}

export function pastedFileName(file: File, fallback: string) {
  if (file.name) return file.name;
  const ext = file.type.split("/")[1]?.split(/[;+]/)[0];
  return fallback + (ext && /^[a-z0-9]{1,10}$/i.test(ext) ? "." + ext : "");
}
