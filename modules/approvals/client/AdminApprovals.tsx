import {
  holdsPrivilege,
  holdsPrivilegeSomewhere,
  useAdminGrants,
  useOrganizationAdminLink,
} from "@open-workspace/client-core/admin";
import type { AdminPageProps } from "@open-workspace/client-core/admin";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { ArrowLeft, ChartColumn, DollarSign, LayoutTemplate, Users } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import type { ApprovalCatalog } from "@open-workspace/core/approvals";
import { useEffect, useState } from "react";
import { approvalsApi } from "./api";
import { ApprovalLimits } from "./ApprovalLimits";
import { Categories } from "./Categories";
import "./approvals.css";

export default function AdminApprovals({ route }: AdminPageProps) {
  const t = useT();
  const grants = useAdminGrants();
  const limits = !grants || holdsPrivilege(grants, ids.organizationRolesManage);
  const management =
    !grants ||
    holdsPrivilege(grants, ids.approvalsCategoriesManage) ||
    holdsPrivilegeSomewhere(grants, ids.approvalsAnalyticsRead, ids.approvalsTemplatesManage);
  return (
    <section className="ap-admin">
      <h1>{t("approvals.admin.approvals.management.name")}</h1>
      {limits && (!management || route === "limits") ? (
        <>
          {management && (
            <Button icon={ArrowLeft} href="#/admin/p/approvals.management">
              {t("approvals.manage")}
            </Button>
          )}
          <ApprovalLimits />
        </>
      ) : (
        management && <ApprovalManagement limits={limits} />
      )}
    </section>
  );
}

function ApprovalManagement({ limits }: { limits: boolean }) {
  const t = useT();
  const roles = useOrganizationAdminLink("#/admin/p/console.roles");
  const [catalog, setCatalog] = useState<ApprovalCatalog>();
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    void approvalsApi
      .catalog()
      .then((result) => {
        if (live) setCatalog(result);
      })
      .catch((cause) => {
        if (live) setError(errorText(cause));
      });
    return () => {
      live = false;
    };
  }, []);
  return (
    <>
      <nav className="ap-actions" aria-label={t("approvals.manage")}>
        <Button icon={LayoutTemplate} href="#/approvals/templates" variant="outlined">
          {t("approvals.nav.templates")}
        </Button>
        {limits && (
          <Button icon={DollarSign} href="#/admin/p/approvals.management/limits" variant="outlined">
            {t("approvals.limits.title")}
          </Button>
        )}
        {catalog?.canAnalyze && (
          <Button icon={ChartColumn} href="#/approvals/analytics" variant="outlined">
            {t("approvals.analytics")}
          </Button>
        )}
        {roles && (
          <Button icon={Users} href={roles} variant="outlined">
            {t("approvals.adminRoles")}
          </Button>
        )}
      </nav>
      {error ? (
        <p role="alert" className="ap-error">
          {error}
        </p>
      ) : !catalog ? (
        <LoadingBar />
      ) : catalog.canManage ? (
        <Categories catalog={catalog} onChange={setCatalog} />
      ) : (
        <p className="ad-lead">{t("approvals.noCategories")}</p>
      )}
    </>
  );
}
