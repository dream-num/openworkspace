import { EMBED_PROTOCOL, embedRoutes } from "@open-workspace/core/embedding";
import type { EmbedEntry, EmbedSessionView } from "@open-workspace/core/embedding";
import { lazy, Suspense, useEffect, useState } from "react";
import { useT } from "../i18n";
import { loadSkinPart } from "../interface";
import { installScrollbars } from "../scrollbars";
import { LoadingBar } from "../ui/LoadingBar";
import { listenForApp, listenForPortal } from "./connection";
import type { EmbedConnection } from "./connection";
import { Picker } from "./Picker";

void loadSkinPart("embed");

const Editor = lazy(() => import("./Editor"));

export function EmbeddedFrame({ entry }: { entry: EmbedEntry }) {
  useEffect(installScrollbars, []);
  const t = useT();
  const title = t(entry === "picker" ? "workspace.embedPickerTitle" : "workspace.embedEditorTitle");
  useEffect(() => {
    document.title = title;
  }, [title]);
  const [connection, setConnection] = useState<EmbedConnection>();
  const [unsupported, setUnsupported] = useState(false);
  const [renewals, setRenewals] = useState(0);
  const [serial, setSerial] = useState(0);
  useEffect(() => {
    // A portal's frame, or else a native app's WebView (K5); a page opened anywhere else waits for nobody.
    const close =
      listenForPortal(entry, (next) => {
        setSerial((value) => value + 1);
        setConnection(next);
      }) ??
      listenForApp(entry, (next, renewed) => {
        if (renewed) setRenewals((count) => count + 1);
        else {
          setSerial((value) => value + 1);
          setConnection(next);
        }
      });
    // oxlint-disable-next-line react/set-state-in-effect -- The unsupported state depends on both host listener registrations failing.
    if (!close) setUnsupported(true);
    return close;
  }, [entry]);
  if (!connection)
    return (
      <main className="emb-message" role={unsupported ? "alert" : "status"}>
        {t(unsupported ? "workspace.embedHostRequired" : "workspace.embedWaiting")}
      </main>
    );
  return <Session key={serial} connection={connection} entry={entry} renewals={renewals} />;
}

function Session({
  connection,
  entry,
  renewals,
}: {
  connection: EmbedConnection;
  entry: EmbedEntry;
  renewals: number;
}) {
  const t = useT();
  const [session, setSession] = useState<EmbedSessionView>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    const check = async () => {
      try {
        const next = await connection.request<EmbedSessionView>(embedRoutes.session, undefined, controller.signal);
        if (controller.signal.aborted) return;
        if (next.entry !== entry || (entry === "editor" && next.resources.length !== 1)) throw new Error();
        setFailed(false);
        setSession(next);
        timer = setTimeout(check, 3000);
      } catch {
        if (controller.signal.aborted) return;
        setFailed(true);
        // The host hears why, so an app can renew the session or close its WebView.
        connection.send({ protocol: EMBED_PROTOCOL, type: "error", code: "unavailable" });
      }
    };
    void check();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [connection, entry, renewals]);
  if (failed)
    return (
      <main className="emb-message" role="alert">
        {t("workspace.embedUnavailable")}
      </main>
    );
  const loading = (
    <main>
      <LoadingBar label={t("workspace.embedLoading")} />
    </main>
  );
  if (!session) return loading;
  if (entry === "picker") return <Picker session={session} connection={connection} />;
  const resource = session.resources[0];
  return (
    <Suspense fallback={loading}>
      <Editor
        key={resource.id + session.access}
        workspace={session.workspace}
        file={resource}
        access={session.access}
        connection={connection}
      />
    </Suspense>
  );
}
