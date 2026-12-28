import { useT } from "@open-workspace/client-core/i18n";
import { UserText } from "@open-workspace/client-core/text";
import { ChevronRight } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import type { ApprovalHubItem } from "@open-workspace/core/approvals";
import { requestPage } from "@open-workspace/core/request";
import { useEffect, useState } from "react";
import { approvalsApi } from "./api";
import { useApprovalRevision } from "./useApprovalRevision";
import "./materials.css";

/** Never move past a decision automatically, or reuse a stale action from the previous queue. */
export default function NextApproval({ excludeId }: { excludeId: string }) {
  const t = useT();
  const [next, setNext] = useState<ApprovalHubItem>();
  const revision = useApprovalRevision(true);
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setNext(undefined);
        void approvalsApi.listHub({ view: "awaiting_me", state: "pending" }).then(
          ({ items }) => {
            if (live)
              setNext(
                items.find(
                  (item) =>
                    item.canDecide &&
                    item.id !== excludeId &&
                    item.subjectRefId !== excludeId &&
                    item.ap3RequestId !== excludeId &&
                    (item.kind === "template" || (item.kind === "file" && item.ap3RequestId)),
                ),
              );
          },
          () => {},
        );
        return () => {
          live = false;
        };
      }),
    [excludeId, revision],
  );
  if (!next) return null;
  const href = next.kind === "file" && next.ap3RequestId ? requestPage(next.ap3RequestId) : next.link;
  return (
    <a className="am-next" href={href}>
      {t("approvals.action.next")} · <UserText>{next.title}</UserText>
      <ChevronRight size={18} />
    </a>
  );
}
