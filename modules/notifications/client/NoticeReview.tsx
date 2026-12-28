import { currentSession, sessionScope, useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import type { NotificationReviewProps } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import type { AttentionItemView } from "@open-workspace/core/attention";
import { Suspense, useEffect, useSyncExternalStore } from "react";
import type { ReactNode } from "react";
import { collapseAttention, mark, refresh } from "./data";

type Review = { scope: string; id: string; render: Parameters<NotificationReviewProps["open"]>[0] };
let active: Review | undefined;
const listeners = new Set<() => void>();
function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
function change(next?: Review) {
  active = next;
  for (const listener of listeners) listener();
}

export function reviewFor(entry: AttentionItemView) {
  if (
    entry.decision ||
    entry.requiresDetailReview ||
    entry.level === "P0" ||
    entry.actions.length ||
    entry.state === "dismissed"
  )
    return;
  const review = appById(entry.app)?.notificationReview;
  if (review && entry.resource?.type === review.resourceType) return review.Content;
}

export function NoticeReview({
  entry,
  placement,
  later,
  onEmpty,
}: {
  entry: AttentionItemView;
  placement: NotificationReviewProps["placement"];
  later?: ReactNode;
  onEmpty?(): void;
}) {
  const t = useT();
  const Content = reviewFor(entry);
  if (!Content || !entry.resource) return null;
  return (
    <Suspense fallback={<LoadingBar label={t("notifications.loading")} />}>
      {/* oxlint-disable-next-line react/static-components -- The review component is supplied by the app that registered the resource type. */}
      <Content
        reference={entry.resource.id}
        placement={placement}
        later={later}
        onEmpty={onEmpty}
        open={(render) => {
          const scope = sessionScope(currentSession());
          if (scope) change({ render, id: entry.id, scope });
        }}
      />
    </Suspense>
  );
}

/** Keep a review alive when its bell popover closes, a card times out, or the inbox is polled. */
export function useNoticeReview() {
  const scope = sessionScope(useSession());
  const review = useSyncExternalStore(subscribe, () => active);
  useEffect(() => {
    if (active && active.scope !== scope) change();
    return () => {
      if (active?.scope === scope) change();
    };
  }, [scope]);
  if (!review || review.scope !== scope) return;
  return review.render((completed) => {
    if (active !== review || sessionScope(currentSession()) !== scope) return;
    change();
    if (completed) void mark({ ids: [review.id] }).then(refresh, refresh);
    else void collapseAttention(review.id).then(refresh, refresh);
  });
}
