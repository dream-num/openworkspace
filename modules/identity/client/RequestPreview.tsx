import { appById } from "@open-workspace/client-core/apps";
import { capabilityLabel } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone, useFormatLocale } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { UserText } from "@open-workspace/client-core/text";
import {
  CalendarDays,
  ClipboardList,
  ExternalLink,
  FileText,
  KeyRound,
  Mail,
} from "@open-workspace/client-core/ui/icons";
import { documentVersionRoute } from "@open-workspace/core/navigation";
import type { RequestEventTime, WorkspaceRequest } from "@open-workspace/core/request";
import { Suspense } from "react";
import type { ReactNode } from "react";
import { ReplyBody } from "./RequestReply";

const previewTypes = {
  access: { icon: FileText, label: "identity.request.type.access" },
  confirmation: { icon: KeyRound, label: "identity.request.type.confirmation" },
  exception: { icon: KeyRound, label: "identity.request.type.exception" },
  grant: { icon: KeyRound, label: "identity.request.type.grant" },
  plan: { icon: ClipboardList, label: "identity.request.plan.acts" },
};

/** Only the calendar operations that resolve the concrete event and its time before the person decides. */
export function calendarAction(request: WorkspaceRequest) {
  if (request.kind !== "confirmation" || !request.shown?.calendar) return;
  return /^calendar\.event\.(create|update|delete)$/.exec(request.capability ?? "")?.[1];
}

export function FactList({ rows }: { rows: [string, ReactNode][] }) {
  return (
    rows.length > 0 && (
      <dl className="rq-facts">
        {rows.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    )
  );
}

function Addresses({ addresses }: { addresses: string[] }) {
  return (
    <span className="rq-addresses">
      {addresses.map((address) => (
        <span className="rq-address" key={address}>
          <UserText>{address}</UserText>
        </span>
      ))}
    </span>
  );
}

function CalendarTime({ value }: { value: RequestEventTime }) {
  const locale = useFormatLocale(),
    t = useT();
  const allDay = value.kind === "allDay";
  // Only absolute instants change with the reader. Zoned and floating values already contain wall time.
  const timeZone = value.kind === "instant" ? displayTimeZone() : "UTC";
  const format = new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    ...(allDay ? {} : { timeStyle: "short" as const }),
    timeZone,
  });
  const parse = (point: string) =>
    Date.parse(allDay ? point + "T00:00:00Z" : value.kind === "instant" ? point : point + "Z");
  const from = parse(value.start),
    to = parse(value.end) - (allDay ? 86_400_000 : 0);
  if (!Number.isFinite(from) || !Number.isFinite(to) || to < from)
    return <UserText>{[value.start, value.end, value.timeZone].filter(Boolean).join(" · ")}</UserText>;
  const range = format.formatRange(new Date(from), new Date(to));
  const zone = allDay
    ? t("identity.request.calendar.allDay")
    : value.kind === "floating"
      ? t("identity.request.calendar.floating")
      : value.kind === "zoned"
        ? (value.timeZone ?? "UTC")
        : timeZone;
  return (
    <>
      {range} · <UserText>{zone}</UserText>
    </>
  );
}

/** Display only addresses the server confirmed, in the envelope fields in which they will be sent. */
function MailPreview({ request, mail }: { request: WorkspaceRequest; mail: NonNullable<WorkspaceRequest["input"]> }) {
  const t = useT();
  const rows: [string, ReactNode][] = [];
  const sender = request.resource?.id ?? mail.mailbox;
  if (typeof sender === "string" && sender)
    rows.push([t("identity.request.mail.from"), <UserText key="from">{sender}</UserText>]);
  const recipients = request.shown?.recipients ?? [];
  const remaining = new Set(recipients);
  for (const header of ["to", "cc", "bcc"] as const) {
    const listed = mail[header];
    if (!Array.isArray(listed)) continue;
    const addresses = new Set(
      listed.filter((entry): entry is string => typeof entry === "string").map((entry) => entry.trim().toLowerCase()),
    );
    const confirmed = recipients.filter((entry) => addresses.has(entry.trim().toLowerCase()));
    if (!confirmed.length) continue;
    rows.push([t(`identity.request.mail.${header}`), <Addresses key={header} addresses={confirmed} />]);
    for (const address of confirmed) remaining.delete(address);
  }
  if (remaining.size)
    rows.push([
      t("identity.request.mail.otherRecipients"),
      <Addresses key="otherRecipients" addresses={[...remaining]} />,
    ]);
  const subject = (typeof mail.subject === "string" && mail.subject.trim()) || t("identity.request.mail.noSubject");
  return (
    <>
      <div className="rq-preview-heading">
        <span className="rq-symbol">
          <Mail size={24} />
        </span>
        <div>
          <p className="rq-caption">{t("identity.request.mail.preview")}</p>
          <h2>
            <UserText>{subject}</UserText>
          </h2>
        </div>
      </div>
      <FactList rows={rows} />
      <section className="rq-prose">
        <h3>{t("identity.request.mail.body")}</h3>
        <p>
          <UserText>{(typeof mail.text === "string" && mail.text) || t("identity.request.mail.empty")}</UserText>
        </p>
      </section>
    </>
  );
}

function PlanActs({ request }: { request: WorkspaceRequest }) {
  const t = useT();
  if (!request.plan) return null;
  return (
    <ol className="rq-plan">
      {request.plan.acts.map((act, index) => (
        <li key={index} data-capability={act.capability}>
          <details>
            <summary aria-label={capabilityLabel(t, act.capability, act)}>
              <strong>
                <UserText>{capabilityLabel(t, act.capability, act)}</UserText>
              </strong>
            </summary>
            <code>{act.capability}</code>
          </details>
          {act.target && (
            <div>
              <UserText>{t("identity.request.plan.on", { type: act.target.type, id: act.target.id })}</UserText>
            </div>
          )}
          <pre>
            <UserText>{JSON.stringify(act.input, null, 2)}</UserText>
          </pre>
          {act.why && (
            <div>
              <UserText>{t("identity.request.plan.why", { why: act.why })}</UserText>
            </div>
          )}
        </li>
      ))}
    </ol>
  );
}

export function RequestPreview({
  request,
  mail,
  reviewingMail,
}: {
  request: WorkspaceRequest;
  mail?: WorkspaceRequest["input"];
  reviewingMail: boolean;
}) {
  const t = useT();
  const locale = useLocale();
  const { resource, shown } = request;
  const fileReview = request.capability === "drive.approval.decide";
  const Materials =
    (fileReview || request.capability === "approvals.request.decide") && appById("approvals")?.approvalMaterials;
  const due = fileReview && shown?.dueAt ? Date.parse(shown.dueAt) : undefined;
  const action = calendarAction(request);
  const description =
    request.capability && (!request.description || request.description === request.capability)
      ? capabilityLabel(t, request.capability, { input: request.input })
      : request.description;
  const access = request.kind === "access";
  const calendar = (request.capability ?? "").startsWith("calendar.event.");
  const publication = shown?.site;
  const { icon: Icon, label } = calendar
    ? { icon: CalendarDays, label: "identity.request.type.calendar" }
    : fileReview
      ? { icon: FileText, label: "identity.request.file.review" }
      : publication
        ? { icon: FileText, label: "identity.request.site.publish" }
        : previewTypes[request.kind];
  const rows: [string, ReactNode][] = [];
  if (!mail && resource && !access && !fileReview && resource.id !== shown?.calendar?.id)
    rows.push([
      t("identity.request.fact.resource"),
      <UserText key="resource">{resource.name ?? resource.id}</UserText>,
    ]);
  if (!mail && shown?.recipients?.length)
    rows.push([
      t("identity.request.fact.recipients"),
      <UserText key="recipients">{shown.recipients.join(", ")}</UserText>,
    ]);
  if (shown?.guests?.length)
    rows.push([t("identity.request.fact.guests"), <UserText key="guests">{shown.guests.join(", ")}</UserText>]);
  if (shown?.calendar) {
    const schedule = shown.calendar;
    if (schedule.title && !action)
      rows.push([t("identity.request.calendar.event"), <UserText key="event">{schedule.title}</UserText>]);
    if (schedule.previous)
      rows.push([t("identity.request.calendar.current"), <CalendarTime key="current" value={schedule.previous} />]);
    if (schedule.proposed)
      rows.push([t("identity.request.calendar.proposed"), <CalendarTime key="proposed" value={schedule.proposed} />]);
    rows.push([t("identity.request.calendar.name"), <UserText key="name">{schedule.name}</UserText>]);
    const scope = request.input?.scope;
    if (action && (scope === "this" || scope === "following" || scope === "all"))
      rows.push([t("identity.request.calendar.scope"), t("identity.request.calendar.scopeValue", { scope })]);
  }
  if (!Materials && shown?.attachments?.length)
    rows.push([
      t(publication ? "identity.request.site.media" : "identity.request.fact.attachments"),
      <UserText key="attachments">
        {shown.attachments
          .map((file) =>
            file.version
              ? t("identity.request.fact.attachmentVersion", { name: file.name ?? file.id, version: file.version })
              : (file.name ?? file.id),
          )
          .join(", ")}
      </UserText>,
    ]);
  if (shown?.audience)
    rows.push([t("identity.request.fact.audience"), <UserText key="audience">{shown.audience}</UserText>]);
  if (publication) {
    rows.push([t("identity.request.site.address"), <UserText key="address">{publication.address}</UserText>]);
    const audience = publication.audience.map((subject) =>
      subject.kind === "members"
        ? t("identity.request.site.members")
        : subject.kind === "group"
          ? t("identity.request.site.group", { id: subject.id ?? "" })
          : (subject.id ?? subject.kind),
    );
    if (publication.inherited) audience.push(t("identity.request.site.inherited"));
    rows.push([
      t("identity.request.fact.audience"),
      <UserText key="audience">{audience.join(", ") || t("identity.request.site.restricted")}</UserText>,
    ]);
  }
  if (shown?.targetVersion)
    rows.push([
      t(fileReview ? "identity.request.file.version" : "identity.request.fact.targetVersion"),
      <UserText key="version">{shown.targetVersion}</UserText>,
    ]);
  if (due !== undefined && Number.isFinite(due))
    rows.push([
      t("identity.request.file.due"),
      <time key="due" dateTime={shown?.dueAt}>
        {displayDate(due, locale, { dateStyle: "medium", timeStyle: "short" })}
      </time>,
    ]);
  return (
    <section className="rq-preview">
      {mail ? (
        <MailPreview request={request} mail={mail} />
      ) : (
        <div className="rq-preview-heading">
          <span className="rq-symbol">
            <Icon size={24} />
          </span>
          <div>
            {resource && (fileReview || (access && resource.name)) ? (
              <>
                <p className="rq-caption">{t(label)}</p>
                <h2>
                  <UserText>{resource.name ?? resource.id}</UserText>
                </h2>
              </>
            ) : action ? (
              <>
                <p className="rq-caption">{t(label)}</p>
                <h2>
                  <UserText>{shown?.calendar?.title || t("identity.request.calendar.untitled")}</UserText>
                </h2>
              </>
            ) : (
              <h2>{t(label)}</h2>
            )}
          </div>
          {(access || fileReview) && resource && request.mayDecide && (
            <a
              className="rq-file-link"
              href={
                fileReview
                  ? "#" + documentVersionRoute(resource.id, Number(shown?.targetVersion) || undefined)
                  : `/d/${encodeURIComponent(resource.id)}`
              }
            >
              {t("identity.request.openFile")}
              <ExternalLink size={16} />
            </a>
          )}
        </div>
      )}
      {Materials && (shown?.attachments?.length || shown?.relatedRequestIds?.length) ? (
        <Suspense fallback={null}>
          <Materials
            files={
              shown.attachments?.map((file) => ({
                fileId: file.id,
                versionNumber: file.version ? Number(file.version) : undefined,
              })) ?? []
            }
            requestIds={shown.relatedRequestIds ?? []}
          />
        </Suspense>
      ) : null}
      {description && !access && !fileReview && !mail && !action && (
        <p>
          <UserText>{description}</UserText>
        </p>
      )}
      <FactList rows={rows} />
      {request.message && !request.systemMessage && (
        <section className="rq-prose">
          <h3>{t("identity.request.message")}</h3>
          <p>
            <UserText>{request.message}</UserText>
          </p>
        </section>
      )}
      {reviewingMail && !mail && <p role="alert">{t("identity.request.mail.unavailable")}</p>}
      {request.kind === "plan" && <PlanActs request={request} />}
      {request.mayDecide && <ReplyBody request={request} />}
    </section>
  );
}
