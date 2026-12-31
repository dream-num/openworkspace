import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { readTextSource } from "@open-workspace/client-core/storage";
import { Button } from "@open-workspace/client-core/ui/Button";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { PreviewMedia } from "@open-workspace/client-core/ui/PreviewMedia";
import { TextPreview } from "@open-workspace/client-core/ui/TextPreview";
import { editorsFor, isOfficePreviewable, viewerFor } from "@open-workspace/client-core/uploads";
import { lazy, Suspense, useEffect, useState } from "react";
import { reviewContent } from "./review-content";

const OfficePreview = lazy(() => import("./OfficePreview"));

type Preview =
  | { snapshot: unknown }
  | { blob: Blob }
  | { text: NonNullable<Awaited<ReturnType<typeof readTextSource>>> }
  | { url: string };

export function ReviewPreview({ file, version }: { file: WorkspaceFile; version?: number }) {
  const t = useT();
  const [attempt, retry] = useState(0);
  const [content, setContent] = useState<Preview | null>();
  const viewer = viewerFor(file);
  const editor = file.kind === "upload" && (isOfficePreviewable(file) || viewer === "pdf") && editorsFor(file)[0];

  useEffect(
    () =>
      scheduleLoad(() => {
        const controller = new AbortController();
        const { signal } = controller;
        let objectUrl: string | undefined;
        async function load(): Promise<Preview | null> {
          if (!editor && file.kind === "upload" && (viewer === "text" || viewer === "markdown")) {
            if (file.protected || file.source || file.trashedAt) return null;
            const text = await readTextSource(file.id, signal, version);
            return text ? { text } : null;
          }
          const body = await reviewContent(file, version, signal);
          if (!body || signal.aborted) return null;
          if (!(body instanceof Blob)) return { snapshot: body };
          if (editor) return { blob: body };
          if (!["pdf", "image", "audio", "video"].includes(viewer)) return null;
          objectUrl = URL.createObjectURL(viewer === "pdf" ? body.slice(0, body.size, "application/pdf") : body);
          return { url: objectUrl };
        }
        setContent(undefined);
        void load()
          .catch(() => null)
          .then((value) => {
            if (!signal.aborted) setContent(value);
          });
        return () => {
          controller.abort();
          if (objectUrl) URL.revokeObjectURL(objectUrl);
        };
      }),
    [file.id, file.kind, file.protected, file.source, version, editor, viewer, attempt],
  );

  const loading = <LoadingBar placement="overlay" label={t("drive.review.loading")} />;
  if (content === undefined) return loading;
  if (content === null)
    return (
      <span role="alert">
        {t(version ? "drive.review.versionMissing" : "drive.noPreviewAvailable")}
        <Button className="text-button" onClick={() => retry(attempt + 1)}>
          {t("drive.preview.retry")}
        </Button>
      </span>
    );
  if ("text" in content) return <TextPreview source={content.text} markdown={viewer === "markdown"} />;
  if ("url" in content) {
    if (viewer === "image" || viewer === "video" || viewer === "audio" || viewer === "pdf") {
      return (
        <PreviewMedia
          kind={viewer}
          src={viewer === "pdf" ? `${content.url}#view=FitH&zoom=page-width&navpanes=0` : content.url}
          name={file.name}
          onError={() => setContent(null)}
        />
      );
    }
    return null;
  }
  return (
    <Suspense fallback={loading}>
      <OfficePreview
        review
        file={file}
        blob={"blob" in content ? content.blob : content}
        editorKind={editor || file.kind}
      />
    </Suspense>
  );
}
