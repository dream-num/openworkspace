import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import type { AgentRule } from "@open-workspace/copilot-contracts";
import { useEffect, useState } from "react";

/**
 * Who set a rule, as people read it. A group is named where the person may see the organization's groups; elsewhere it
 * is one they belong to, never its id.
 */
export function useRuleLevel(rules: readonly AgentRule[]) {
  const t = useT();
  const [groups, setGroups] = useState<ReadonlyMap<string, string>>(new Map());
  const asked = rules.some((rule) => rule.level === "group");
  useEffect(() => {
    if (!asked) return;
    let active = true;
    void callCapability<{ id: string; name: string }[]>("organization.group.list").then(
      (found) => {
        if (active) setGroups(new Map(found.map((group) => [group.id, group.name])));
      },
      () => undefined,
    );
    return () => {
      active = false;
    };
  }, [asked]);
  return (rule: AgentRule) => {
    if (rule.level !== "group") return t(`copilot.rules.level.${rule.level}`);
    const names = (rule.groups ?? []).flatMap((id) => groups.get(id) ?? []);
    return names.length
      ? t("copilot.rules.level.group", { groups: names.join(", ") })
      : t("copilot.rules.level.ownGroup");
  };
}
