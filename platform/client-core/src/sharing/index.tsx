import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useSession } from "../account";
import { appById, kindById, turnedOff } from "../apps";
import type { DeliveryItem } from "../apps";
import { useT } from "../i18n";
import { canAttachCopy } from "../model";
import type { WorkspaceFile } from "../model";
import { workspaceLink } from "../server";
import { errorText, Popover } from "../shell";
import { sharingHere } from "../storage";
import { ChevronDown, Link, Mail, MessageSquareText, UserPlus } from "../ui/icons";
import "./button.css";

const Dialog = lazy(() => import("./ShareDialog").then((module) => ({ default: module.DeliveryDialog })));

type Action = "manage" | "copy" | "chat" | "mail" | "attachment";
type Target = WorkspaceFile | { resolve: () => Promise<DeliveryItem> };
type Panel = { item: DeliveryItem; files?: WorkspaceFile[]; mode: "manage" | "chat" };

function resolver(target: Target) {
  if ("resolve" in target) return target.resolve;
  const resolve = kindById(target.kind)?.delivery;
  return resolve ? () => resolve(target.id) : undefined;
}

/** One action list feeds split buttons, context menus and existing app commands. Resolve at use time so
 * a revoked publication or a changed recipient scope is never taken from a cached list card. */
export function useSharing(files?: WorkspaceFile[] | (() => Promise<WorkspaceFile[]>)) {
  const t = useT();
  const session = useSession();
  const [panel, setPanel] = useState<Panel>();
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  const scope = session?.principal;
  const identity = scope?.workspace?.id + "/" + scope?.user.id;
  const current = useRef(identity);
  const [panelOwner, setPanelOwner] = useState(identity);
  if (panelOwner !== identity) {
    setPanelOwner(identity);
    setPanel(undefined);
    setNotice("");
  }
  useEffect(() => {
    current.current = identity;

    return () => {
      current.current = "";
    };
  }, [identity]);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(""), 4000);
    return () => clearTimeout(timer);
  }, [notice]);

  function enabled(id: string) {
    const app = appById(id);
    return app && app.state !== "planned" && !turnedOff(app, session?.servicesOff) ? app : undefined;
  }

  const canChat = sharingHere() && Boolean(enabled("chat"));
  const canMail = sharingHere() && Boolean(enabled("mail")?.composeShared);

  async function open(action: Action, target: Target) {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setNotice("");
    try {
      const resolve = resolver(target);
      const item: DeliveryItem | undefined = resolve
        ? await resolve()
        : "id" in target
          ? { file: target, title: target.name }
          : undefined;
      if (!item || current.current !== identity) return;
      const { file, publication } = item;
      if (action === "manage" || action === "chat") {
        if (!sharingHere() || (action === "manage" ? !file : !enabled("chat"))) {
          setNotice(t("workspace.askForAccess"));
          return;
        }
        const catalog = action === "manage" && typeof files === "function" ? await files() : undefined;
        if (current.current === identity) setPanel({ item, mode: action, files: catalog });
        return;
      }
      if (publication && !publication.reply) {
        setNotice(t("workspace.send.unpublished"));
        return;
      }
      const link = publication?.reply && workspaceLink("/" + publication.reply);
      if (action === "copy") {
        const url = link || (file && workspaceLink("/d/" + file.id));
        if (!url) return;
        await navigator.clipboard.writeText(url);
        setNotice(t("workspace.share.linkCopied"));
        return;
      }
      const compose = enabled("mail")?.composeShared;
      if (!sharingHere() || !compose || !scope?.workspace) {
        setNotice(t("workspace.send.noMailbox"));
        return;
      }
      // Preparing a draft never grants rights. Mail checks the actual recipients before it sends.
      await compose({
        user: scope.user.id,
        workspace: scope.workspace.id,
        subject: item.title,
        text: link || "",
        file: publication ? undefined : file,
        ...(action === "attachment" ? { asAttachment: true } : {}),
      });
    } catch (error) {
      setNotice(action === "copy" ? t("workspace.send.copyFailed") : errorText(error));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  function actions(target: Target, shortcuts = false) {
    const entry = (action: Action, label: string, Icon: typeof Link, disabled = false) => ({
      id: (shortcuts ? "send." : "share.") + action,
      label,
      icon: <Icon size={18} />,
      disabled: disabled || busy,
      run: () => void open(action, target),
    });
    const send = [];
    if (canChat) send.push(entry("chat", t("workspace.send.chat"), MessageSquareText));
    if (canMail) {
      if (shortcuts && "id" in target && canAttachCopy(target)) {
        send.push(entry("attachment", t("workspace.send.attachment"), Mail));
      } else {
        send.push(entry("mail", t("workspace.send.email"), Mail));
      }
    }
    if (shortcuts) return send;
    return [
      entry("copy", t(resolver(target) ? "workspace.send.copyReply" : "workspace.copyLink"), Link),
      ...send,
      entry("manage", t("workspace.send.manage"), UserPlus, !sharingHere()),
    ];
  }

  const sendActions = (file: WorkspaceFile) => (file.source ? [] : actions(file, true));

  const renderOverlay = (onParts?: () => void) => (
    <>
      {panel && (
        <Suspense fallback={null}>
          <Dialog
            item={panel.item}
            mode={panel.mode}
            onParts={onParts}
            files={Array.isArray(files) ? files : panel.files}
            onClose={() => setPanel(undefined)}
          />
        </Suspense>
      )}
      {notice &&
        createPortal(
          <div className="sh-feedback">
            <output>{notice}</output>
          </div>,
          document.body,
        )}
    </>
  );
  return {
    actions,
    sendActions,
    canChat,
    canMail,
    open,
    renderOverlay,
    overlay: renderOverlay(),
    busy,
    isOpen: Boolean(panel),
  };
}

/** The primary button always opens access management. The arrow only opens shortcuts. */
export function ShareButton({
  sharing,
  target,
  compact,
  beforeOpen,
}: {
  sharing: ReturnType<typeof useSharing>;
  target: Target;
  compact?: boolean;
  beforeOpen?: (open: () => void) => void;
}) {
  const t = useT();
  const run = (open: () => void) => (beforeOpen ? beforeOpen(open) : open());
  return (
    <span className={compact ? "sh-split sh-compact" : "sh-split"}>
      <button
        type="button"
        className="sh-primary"
        aria-label={t("workspace.share")}
        disabled={sharing.busy || !sharingHere()}
        title={t(sharingHere() ? "workspace.send.manage" : "workspace.availableOnceTheServerIsConnected")}
        onClick={() => run(() => void sharing.open("manage", target))}
      >
        <UserPlus size={18} />
        <span>{t("workspace.share")}</span>
      </button>
      <Popover className="sh-shortcuts" label={t("workspace.send.options")} icon={<ChevronDown size={18} />}>
        {sharing.actions(target).map((action) => (
          <button key={action.id} type="button" disabled={action.disabled} onClick={() => run(action.run)}>
            {action.icon}
            {action.label}
          </button>
        ))}
      </Popover>
    </span>
  );
}
