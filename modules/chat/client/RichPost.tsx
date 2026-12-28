import type { ChatPost } from "@open-workspace/chat-contracts";
import { useT } from "@open-workspace/client-core/i18n";
import { canPreviewResource, ResourceCard, ResourceCardThumbnail } from "@open-workspace/client-core/ResourceCard";
import { ProductIcon } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { CopyLinkButton } from "@open-workspace/client-core/ui/CopyLinkButton";
import { ExternalLink, Lock } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import type { ResolvedCard, ResolvedCardOk } from "@open-workspace/core/resource-links";
import "./rich-post.css";

export function RichPost({ post, cards, pending }: { post: ChatPost; cards?: ResolvedCard[]; pending?: boolean }) {
  const t = useT();
  const visible = cards?.filter((card) => card.state !== "restricted") ?? [];
  const restricted = (cards?.length ?? 0) - visible.length;
  const previews = visible.filter(
    (card): card is ResolvedCardOk => card.state === "ok" && !!card.url && canPreviewResource(card),
  );
  // A site with a sign-up form is one invitation. Keep the form as an action even for its editor.
  const signUp =
    visible.length === 2 && visible.some((card) => card.state === "ok" && card.kind === "form")
      ? previews.find((card) => card.kind === "site")
      : undefined;
  const cover = signUp ?? (previews.length === 1 ? previews[0] : undefined);
  const gallery = !cover && previews.length > 1;
  const layout = !gallery ? "actions" : visible.length > 3 ? "list" : "grid";
  return (
    <section className="ch-post" aria-label={post.title}>
      <h3 dir="auto">{post.title}</h3>
      <div className="ch-post-content">
        {pending && <LoadingBar placement="list" label={t("chat.loading")} />}
        {cover?.url && (
          <div key={cover.url} className="ch-copyable ow-copy-target" data-placement="cover">
            <a
              className="ch-post-cover"
              href={cover.url}
              target="_blank"
              rel="noopener noreferrer"
              aria-label={t("workspace.resourceCard.openFile", { name: cover.name })}
            >
              <ResourceCardThumbnail card={cover} className="ch-post-thumbnail" />
            </a>
            <CopyLinkButton name={cover.name} url={cover.url} />
          </div>
        )}
        <p dir="auto">{post.lead}</p>
        <ul>
          {post.points.map((point, i) => (
            <li key={i} dir="auto">
              <strong>{point.label}</strong> {point.detail}
            </li>
          ))}
        </ul>
        {!!cards?.length && (
          <div className="ch-post-links" data-layout={layout} data-count={visible.length}>
            {visible.map((card, i) => {
              if (card.state !== "ok" || !card.url) return <ResourceCard key={i} card={card} compact openInNewTab />;
              return (
                <div
                  key={card.url}
                  className="ch-copyable ow-copy-target"
                  data-placement={gallery ? "asset" : "action"}
                >
                  {gallery ? (
                    <a
                      className="ch-post-asset"
                      href={card.url}
                      target="_blank"
                      rel="noopener noreferrer"
                      title={card.name}
                    >
                      <span className="ch-post-preview" aria-hidden>
                        {canPreviewResource(card) ? (
                          <ResourceCardThumbnail card={card} className="ch-post-thumbnail" />
                        ) : (
                          <ProductIcon kind={card.kind} size={32} />
                        )}
                      </span>
                      <span className="ch-post-label">
                        <ProductIcon kind={card.kind} size={18} />
                        <bdi>{card.name}</bdi>
                        <ExternalLink size={14} aria-hidden />
                      </span>
                    </a>
                  ) : (
                    <Button
                      href={card.url}
                      target="_blank"
                      rel="noopener noreferrer"
                      variant={signUp && card.kind === "form" ? "tonal" : "outlined"}
                    >
                      <bdi>{card.name}</bdi>
                      <ExternalLink size={16} aria-hidden />
                    </Button>
                  )}
                  <CopyLinkButton name={card.name} url={card.url} />
                </div>
              );
            })}
            {restricted > 0 && (
              <span className="ch-post-restricted">
                <Lock size={16} aria-hidden />
                {t("chat.post.restricted", { count: restricted })}
              </span>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
