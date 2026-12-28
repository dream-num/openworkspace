import { useSession } from "@open-workspace/client-core/account";
import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { appById, turnedOff } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import { RefreshCw, Search, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import { MAIL_AI_QUESTION_LIMIT } from "@open-workspace/mail-contracts";
import type { MailAiAskResult, MailAiCrmContextResult } from "@open-workspace/mail-contracts";
import { useCallback, useEffect, useRef, useState } from "react";
import type { FormEvent, ReactNode } from "react";
import { mailApi } from "./api";

/*
 * Mail AI Side Panel (BP24; MAI-002, MAI-005):
 * - Thread & mailbox Q&A with grounded citations linked directly to readable emails
 * - Live CRM contact, account, opportunity & activity context via unified X6/X8 OUTSIDE_CONNECTIONS_PORT
 */

/** A mailbox may have its own model even when the workspace assistant is off. */
export function MailAiPanel({ children, onClose }: { children: ReactNode; onClose(): void }) {
  const t = useT();
  return (
    <aside className="ml-ai-panel" aria-label={t("mail.ai.panel.title")}>
      <header className="ml-ai-panel-head">
        <div className="ml-ai-panel-title">
          <AgentEntryMark size={18} />
          <h2>{t("mail.ai.panel.title")}</h2>
        </div>
        <button
          type="button"
          className="ml-round small"
          aria-label={t("mail.read.close")}
          title={t("mail.read.close")}
          onClick={onClose}
        >
          <X size={16} />
        </button>
      </header>
      {children}
    </aside>
  );
}

export function MailAiContent({
  mailbox,
  messageId,
  subject,
  initialQuestion,
}: {
  mailbox: string;
  messageId?: string;
  subject?: string;
  initialQuestion?: string;
}) {
  const t = useT();
  const session = useSession();
  const connections = appById("connections");
  const connectionsEnabled = connections && !turnedOff(connections, session?.servicesOff);
  const canConnect = connectionsEnabled && connections.account?.(session?.principal?.workspace);

  const [scope, setScope] = useState<"thread" | "mailbox">(messageId ? "thread" : "mailbox");
  const [question, setQuestion] = useState(initialQuestion ?? "");
  const [asking, setAsking] = useState(false);
  const [qa, setQa] = useState<MailAiAskResult>();
  const [qaProblem, setQaProblem] = useState("");

  const [crmLoading, setCrmLoading] = useState(false);
  const [crm, setCrm] = useState<MailAiCrmContextResult>();
  const [crmProblem, setCrmProblem] = useState("");
  const [crmSearch, setCrmSearch] = useState("");
  const crmRequest = useRef(0);
  const questionLabel = t(
    scope === "thread" && messageId ? "mail.ai.ask.placeholderThread" : "mail.ai.ask.placeholder",
  );

  function changeScope(next: "thread" | "mailbox") {
    if (scope === next) return;
    setScope(next);
    setQa(undefined);
    setQaProblem("");
  }

  const loadCrm = useCallback(
    (extraQuery?: string) => {
      const request = ++crmRequest.current;
      setCrmLoading(true);
      setCrmProblem("");
      const queryText = extraQuery?.trim();
      const looksLikeEmail = Boolean(queryText && queryText.includes("@"));
      void mailApi
        .aiCrmContext({
          mailbox,
          ...(messageId && !queryText ? { message: messageId } : {}),
          ...(looksLikeEmail ? { email: queryText } : queryText ? { query: queryText } : {}),
        })
        .then(
          (result) => {
            if (request === crmRequest.current) setCrm(result);
          },
          (failure) => {
            if (request === crmRequest.current) setCrmProblem(errorText(failure));
          },
        )
        .finally(() => {
          if (request === crmRequest.current) setCrmLoading(false);
        });
      return () => {
        crmRequest.current++;
      };
    },
    [mailbox, messageId],
  );

  useEffect(() => scheduleLoad(() => loadCrm()), [loadCrm]);

  async function submitQuestion(event: FormEvent) {
    event.preventDefault();
    if (asking || !question.trim()) return;
    setAsking(true);
    setQaProblem("");
    try {
      const result = await mailApi.aiAsk({
        mailbox,
        question: question.trim(),
        ...(scope === "thread" && messageId ? { message: messageId } : {}),
        includeCrmContext: true,
      });
      setQa(result);
    } catch (failure) {
      setQaProblem(errorText(failure));
    } finally {
      setAsking(false);
    }
  }

  function submitCrmSearch(event: FormEvent) {
    event.preventDefault();
    loadCrm(crmSearch);
  }

  const hasCrmRecords = Boolean(
    crm?.results.some(
      (item) => item.contacts.length || item.accounts.length || item.opportunities.length || item.activities.length,
    ),
  );

  return (
    <div className="ml-ai-panel-body">
      <section className="ml-ai-section" aria-label={t("mail.ai.ask.title")}>
        {messageId && (
          <fieldset className="ml-ai-scope ow-group" aria-label={t("mail.ai.ask.scope")}>
            <button
              type="button"
              className={`ml-ai-chip ${scope === "thread" ? "active" : ""}`}
              aria-pressed={scope === "thread"}
              disabled={asking}
              onClick={() => changeScope("thread")}
            >
              {t("mail.ai.ask.scopeThread")}
            </button>
            <button
              type="button"
              className={`ml-ai-chip ${scope === "mailbox" ? "active" : ""}`}
              aria-pressed={scope === "mailbox"}
              disabled={asking}
              onClick={() => changeScope("mailbox")}
            >
              {t("mail.ai.ask.scopeMailbox")}
            </button>
          </fieldset>
        )}
        {scope === "thread" && subject && (
          <p className="ml-muted ml-ai-context-label">{t("mail.ai.ask.openThread", { subject })}</p>
        )}
        <form className="ml-ai-ask-form" onSubmit={(event) => void submitQuestion(event)}>
          <label className="ml-visually-hidden" htmlFor="ml-ai-question">
            {questionLabel}
          </label>
          <textarea
            id="ml-ai-question"
            rows={2}
            maxLength={MAIL_AI_QUESTION_LIMIT}
            disabled={asking}
            placeholder={questionLabel}
            value={question}
            onChange={(event) => setQuestion(event.target.value)}
          />
          <button
            type="submit"
            className="ml-filled"
            {...pendingButton(asking, !question.trim(), t("mail.ai.ask.working"))}
          >
            {t("mail.ai.ask.submit")}
          </button>
        </form>
        {qaProblem && (
          <p className="ml-problem" role="alert">
            {qaProblem}
          </p>
        )}
        {qa && (
          <article className="ml-ai-answer" aria-label={t("mail.ai.ask.answer")}>
            <p>{qa.answer}</p>
            {qa.citations.length > 0 && (
              <div className="ml-ai-citations">
                <h4>{t("mail.ai.ask.citations")}</h4>
                <ul>
                  {qa.citations.map((cite) => (
                    <li key={cite.message}>
                      <a href={`#/mail/${encodeURIComponent(cite.mailbox)}/all/${encodeURIComponent(cite.message)}`}>
                        <strong>{cite.subject || t("mail.web.noSubject")}</strong>
                        <span className="ml-muted">{cite.from}</span>
                        <span>{cite.excerpt}</span>
                      </a>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </article>
        )}
      </section>

      <section className="ml-ai-section" aria-label={t("mail.ai.crm.title")}>
        <header className="ml-ai-section-head">
          <h3>{t("mail.ai.crm.title")}</h3>
          <button
            type="button"
            className="ml-round small"
            aria-label={t("mail.ai.crm.refresh")}
            title={t("mail.ai.crm.refresh")}
            disabled={crmLoading}
            onClick={() => loadCrm(crmSearch)}
          >
            <RefreshCw size={16} />
          </button>
        </header>
        {crmLoading && <LoadingBar label={t("mail.ai.crm.loading")} />}
        {crmProblem && (
          <p className="ml-problem" role="alert">
            {crmProblem}
          </p>
        )}
        {crm && !crm.configured && (
          <div className="ml-ai-crm-empty">
            <p className="ml-muted">{t(connectionsEnabled ? "mail.ai.crm.unconfigured" : "mail.ai.crm.unavailable")}</p>
            {canConnect && (
              <a className="ml-text-button" href="#/connections">
                {t("mail.ai.crm.openConnectors")}
              </a>
            )}
          </div>
        )}
        {crm && crm.configured && (
          <>
            <form className="ml-ai-crm-search" onSubmit={submitCrmSearch}>
              <Search size={16} aria-hidden="true" />
              <input
                type="search"
                aria-label={t("mail.ai.crm.searchLabel")}
                placeholder={t("mail.ai.crm.searchPlaceholder")}
                value={crmSearch}
                onChange={(event) => setCrmSearch(event.target.value)}
              />
              <button type="submit" className="ml-text-button" disabled={crmLoading}>
                {t("mail.web.search")}
              </button>
            </form>
            {!hasCrmRecords && !crmLoading && <p className="ml-muted">{t("mail.ai.crm.noMatches")}</p>}
            {crm.results.map((entry) => (
              <div key={entry.connectorId} className="ml-ai-crm-source">
                <header className="ml-ai-crm-source-head">
                  <strong>{entry.connectorName}</strong>
                  {entry.vendorLabel && <span className="ml-ai-badge">{entry.vendorLabel}</span>}
                </header>
                {entry.contacts.length > 0 && (
                  <div className="ml-ai-crm-group">
                    <h4>{t("mail.ai.crm.contacts")}</h4>
                    <ul>
                      {entry.contacts.map((contact) => (
                        <li key={contact.id}>
                          <strong>{contact.name}</strong>
                          {contact.title && <span className="ml-muted">{contact.title}</span>}
                          {contact.email && <span className="ml-muted">{contact.email}</span>}
                          {contact.accountName && <span className="ml-muted">{contact.accountName}</span>}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {entry.accounts.length > 0 && (
                  <div className="ml-ai-crm-group">
                    <h4>{t("mail.ai.crm.accounts")}</h4>
                    <ul>
                      {entry.accounts.map((account) => (
                        <li key={account.id}>
                          <strong>{account.name}</strong>
                          {account.stage && <span className="ml-ai-meta">{account.stage}</span>}
                          {account.industry && <span className="ml-muted">{account.industry}</span>}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {entry.opportunities.length > 0 && (
                  <div className="ml-ai-crm-group">
                    <h4>{t("mail.ai.crm.opportunities")}</h4>
                    <ul>
                      {entry.opportunities.map((opp) => (
                        <li key={opp.id}>
                          <strong>{opp.name}</strong>
                          <span className="ml-ai-meta">{opp.stage}</span>
                          {opp.amount !== undefined && (
                            <span className="ml-muted">{displayMoney(opp.amount, opp.currency ?? "USD")}</span>
                          )}
                          {opp.closeDate && <span className="ml-muted">{opp.closeDate}</span>}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {entry.activities.length > 0 && (
                  <div className="ml-ai-crm-group">
                    <h4>{t("mail.ai.crm.activities")}</h4>
                    <ul>
                      {entry.activities.map((activity) => (
                        <li key={activity.id}>
                          <span className="ml-ai-meta">{activity.kind}</span>
                          <span>{activity.summary}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            ))}
          </>
        )}
      </section>
    </div>
  );
}
