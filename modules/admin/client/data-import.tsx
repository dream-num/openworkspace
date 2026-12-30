import ImportWizard from "@open-workspace/client-core/export-import";
import { useT } from "@open-workspace/client-core/i18n";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useMemo } from "react";
import { useAdminMembers } from "./useAdminDirectory";

/*
 * Security › Data import (BP53): organization administrators run dry-run previews and queued imports
 * from Google Takeout, Feishu, DingTalk, or generic export files on behalf of any active non-guest member,
 * with full audit trail visibility in Admin › Reporting › Audit and investigation.
 */

export default function DataImport() {
  const t = useT();
  const { members, failure } = useAdminMembers();
  const targets = useMemo(
    () =>
      members
        ?.filter((member) => member.state === "active" && member.role !== "guest")
        .map(({ userId, name, email }) => ({ id: userId, name, ...(email ? { email } : {}) })),
    [members],
  );

  return (
    <>
      <h1>{t("admin.dataImport.title")}</h1>
      <p className="ad-lead">{t("admin.dataImport.lead")}</p>
      <div className="ad-actions">
        <a className="ad-button" href="#/admin/p/console.audit">
          {t("admin.dataImport.viewAudit")}
        </a>
      </div>
      {targets || failure ? (
        <ImportWizard mode="admin" members={targets ?? []} />
      ) : (
        <LoadingBar label={t("admin.loading")} />
      )}
    </>
  );
}
