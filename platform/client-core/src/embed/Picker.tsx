import { EMBED_PROTOCOL } from "@open-workspace/core/embedding";
import type { EmbedResource, EmbedSessionView } from "@open-workspace/core/embedding";
import { fileRef } from "@open-workspace/core/files";
import { useState } from "react";
import { useLocale, useT } from "../i18n";
import { nameFilter } from "../names";
import { ProductIcon } from "../shell";
import { UserText } from "../text";
import { Search } from "../ui/icons";
import type { EmbedConnection } from "./connection";

export function Picker({ session, connection }: { session: EmbedSessionView; connection: EmbedConnection }) {
  const t = useT();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState("");
  const locale = useLocale();
  const matches = nameFilter(query, locale);
  const files = session.resources.filter((file) => matches(file.name));
  const pick = (file: EmbedResource) =>
    connection.send({ protocol: EMBED_PROTOCOL, type: "picked", resource: fileRef(session.workspace, file.id) });
  const chosen = files.find((file) => file.id === selected);
  return (
    <main className="emb-picker">
      <h1>{t("workspace.embedPickFile")}</h1>
      <label className="emb-search">
        <Search size={20} />
        <input
          type="search"
          aria-label={t("workspace.embedSearch")}
          placeholder={t("workspace.embedSearch")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      <div className="emb-tabs">
        <strong>{t("workspace.embedFiles")}</strong>
        <button
          disabled
          // oxlint-disable-next-line jsx-a11y/role-supports-aria-props -- aria-description is a global ARIA attribute and supplies extra context without changing the accessible name.
          aria-description={t("workspace.embedUploadUnavailable")}
          title={t("workspace.embedUploadUnavailable")}
        >
          {t("workspace.embedUpload")}
        </button>
      </div>
      <fieldset className="ow-group emb-files" aria-label={t("workspace.embedFiles")}>
        {files.length ? (
          files.map((file) => (
            <button
              key={file.id}
              className="emb-file"
              aria-pressed={selected === file.id}
              onClick={() => setSelected(file.id)}
              onDoubleClick={() => pick(file)}
            >
              <ProductIcon kind={file.kind} size={24} />
              <UserText>{file.name}</UserText>
            </button>
          ))
        ) : (
          <p>
            <output>{t(query ? "workspace.embedNoMatches" : "workspace.embedNoFiles")}</output>
          </p>
        )}
      </fieldset>
      <footer>
        <button onClick={() => connection.send({ protocol: EMBED_PROTOCOL, type: "cancelled" })}>
          {t("workspace.cancel")}
        </button>
        <button className="emb-primary" disabled={!chosen} onClick={() => chosen && pick(chosen)}>
          {t("workspace.embedSelect")}
        </button>
      </footer>
    </main>
  );
}
