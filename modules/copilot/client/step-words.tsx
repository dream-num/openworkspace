import { capabilityLabel } from "@open-workspace/client-core/capabilities";
import type { useT } from "@open-workspace/client-core/i18n";
import {
  CircleAlert,
  CircleCheck,
  Clock3,
  ProgressActivity,
  TriangleAlert,
} from "@open-workspace/client-core/ui/icons";
import { DEVICE_ACT } from "@open-workspace/copilot-contracts";
import type { RunStep } from "@open-workspace/copilot-contracts";
import { knowledgeCapabilities } from "@open-workspace/core/knowledge";
import { capability } from "./availability";

/* What a step of the assistant's work is called and how it ended, wherever it is drawn: in the conversation, and where the work was asked for. */

export const outcomeIcon = (outcome: RunStep["outcome"]) =>
  outcome === "done" ? (
    <CircleCheck size={18} />
  ) : outcome === "running" ? (
    <ProgressActivity size={18} className="cp-spin" />
  ) : outcome === "waiting" ? (
    <Clock3 size={18} />
  ) : outcome === "conflict" ? (
    <TriangleAlert size={18} />
  ) : (
    <CircleAlert size={18} />
  );

function stepTitle(capability: string, scoped: boolean, t: ReturnType<typeof useT>) {
  if (capability === "office.document.create") return t("copilot.step.createOffice");
  if (capability === "office.document.export") return t("copilot.step.exportOffice");
  if (capability === "office.doc.read") return t("copilot.step.readDoc");
  if (capability === "office.doc.write") return t("copilot.step.writeDoc");
  if (capability === "office.sheet.read") return t("copilot.step.readSheet");
  if (capability === "office.sheet.write") return t("copilot.step.writeSheet");
  if (capability === "office.slide.read") return t("copilot.step.readSlides");
  if (capability === "office.slide.change") return t("copilot.step.changeSlides");
  if (capability === "office.slide.add") return t("copilot.step.addSlides");
  if (capability === "workspace.task.get") return t("copilot.step.checkTask");
  if (capability === "sites.part.read") return t("copilot.sitePart.read");
  if (capability === "sites.part.replace") return t("copilot.sitePart.replace");
  if (scoped && capability === "automation.connection.read") return t("copilot.source.read");
  if (scoped && capability === knowledgeCapabilities.search.id) return t("copilot.source.search");
}

/** A step on the person's computer is the command or the file that its program wrote down. */
export const stepWords = (
  t: ReturnType<typeof useT>,
  { capability, title }: Pick<RunStep, "capability" | "title">,
  { key, scoped = false }: { key?: string; scoped?: boolean } = {},
) =>
  stepTitle(capability, scoped, t) ||
  (capability === DEVICE_ACT && title) ||
  capabilityLabel(t, capability, { description: title, key });

/** What becomes of a call that its person is asked to allow, in words. */
export const askEffect = (id: string, effect?: string) =>
  effect === "destructive"
    ? "copilot.ask.destructive"
    : id === capability("organization.invitation.create")
      ? "copilot.ask.invitation"
      : effect === "write"
        ? "copilot.ask.write"
        : "copilot.ask.external";
