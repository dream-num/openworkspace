import { useEffect, useState } from "react";
import { useT } from "../i18n";
import { workspaceLink } from "../server";
import { IconButton } from "./IconButton";
import { Check, CircleAlert, Copy } from "./icons";
import "./copy-link-button.css";

/** Place beside the link inside an ow-copy-target. Keep the link and the button independently focusable. */
export function CopyLinkButton({
  url,
  name,
  onCopy,
}: {
  url: string;
  name?: string;
  onCopy?: () => void | Promise<void>;
}) {
  const t = useT();
  const [state, setState] = useState<"idle" | "pending" | "copied" | "failed">("idle");
  useEffect(() => {
    if (state !== "copied" && state !== "failed") return;
    const timer = window.setTimeout(() => setState("idle"), 1800);
    return () => window.clearTimeout(timer);
  }, [state]);

  async function copy() {
    if (state === "pending") return;
    setState("pending");
    try {
      if (onCopy) await onCopy();
      else await navigator.clipboard.writeText(workspaceLink(url));
      setState("copied");
    } catch {
      setState("failed");
    }
  }

  const feedback =
    state === "copied"
      ? t("workspace.resourceCard.linkCopied")
      : state === "failed"
        ? t("workspace.resourceCard.copyFailed")
        : "";
  const label = name ? t("workspace.resourceCard.copyNamedLink", { name }) : t("workspace.resourceCard.copyLink");
  return (
    <span className="ow-copy-action" data-copy={state}>
      <IconButton
        className="ow-copy-link"
        size="sm"
        aria-busy={state === "pending"}
        data-ow-custom-tooltip={state === "failed" ? "" : undefined}
        title={state === "failed" ? "" : undefined}
        label={feedback || label}
        icon={state === "copied" ? Check : state === "failed" ? CircleAlert : Copy}
        onClick={(event) => {
          event.stopPropagation();
          void copy();
        }}
      />
      <span className={state === "failed" ? "ow-copy-error" : "sr-only"}>
        <output>{feedback}</output>
      </span>
    </span>
  );
}
