import type { AppManifest } from "@open-workspace/client-core/apps";
import { registerAttentionDetailRenderer } from "@open-workspace/client-core/attention";
import type { AttentionDetailRenderer } from "@open-workspace/client-core/attention";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { ShieldCheck } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { LEARNING_ATTENTION_KINDS } from "@open-workspace/core/attention";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import { lazy, Suspense } from "react";

const Recommendation = lazy(() => import("./MyLearningPage").then((page) => ({ default: page.Recommendation })));
const renderSuggestion: AttentionDetailRenderer = (item, actions) => {
  if (!item.resource || ["dismissed", "expired", "decided"].includes(item.state)) return null;
  const { type, id } = item.resource;
  const category =
    item.app === "models" && type === "models.learning"
      ? "flow"
      : item.app === "copilot" && type.startsWith("copilot.learning.")
        ? type.slice("copilot.learning.".length)
        : "";
  if (!category) return null;
  return (
    <Suspense fallback={<LoadingBar />}>
      <Recommendation actions={actions} key={item.id} reference={id} category={category} />
    </Suspense>
  );
};
renderSuggestion.suggestionSource = "copilot";
registerAttentionDetailRenderer(LEARNING_ATTENTION_KINDS.flow, renderSuggestion);
registerAttentionDetailRenderer(LEARNING_ATTENTION_KINDS.suggestion, renderSuggestion);

registerMessages(
  "models",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/**
 * Personal learning privacy view (Part L.6): "What of my work was used for learning",
 * placed in the account menu right beside My agents. Lazy-loaded so the initial bundle stays small.
 */
export const myLearning: AppManifest = {
  id: "my-learning",
  service: "models",
  name: "What of my work was used for learning",
  messages: "models",
  color: "#1a73e8",
  icon: ShieldCheck,
  account: (workspace) => workspace?.role !== "guest",
  requiresModel: true,
  requiresSuite: FEATURE_SUITES.aiOperations,
  Page: lazy(() => import("./MyLearningPage")),
};
