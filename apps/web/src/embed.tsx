import { bootInterfacePack } from "@open-workspace/client-core/boot";
import "@open-workspace/client-core/base.css";
import { EmbeddedFrame } from "@open-workspace/client-core/embed";
import { loadLocale } from "@open-workspace/client-core/i18n";
import { loadSkinPart } from "@open-workspace/client-core/interface";
import { createRoot } from "react-dom/client";
import "./apps";
import { installedInterfaces } from "./interfaces";

const entry = document.documentElement.dataset.entry === "editor" ? "editor" : "picker";
void Promise.allSettled([bootInterfacePack(installedInterfaces).then(() => loadSkinPart("embed")), loadLocale()]).then(
  () => createRoot(document.getElementById("root")!).render(<EmbeddedFrame entry={entry} />),
);
