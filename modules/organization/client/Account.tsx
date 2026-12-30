import { Avatar } from "@open-workspace/client-core/AccountMenu";
import { useT } from "@open-workspace/client-core/i18n";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { adminPrivilegeIds } from "@open-workspace/core/admin-privileges";
import {
  MAX_SEAT_LIMIT,
  MAX_SEAT_WARNING_PERCENT,
  MIN_SEAT_LIMIT,
  MIN_SEAT_WARNING_PERCENT,
  seatEnforcements,
} from "@open-workspace/core/directory-admin";
import type { SeatEnforcement, SeatOverview } from "@open-workspace/core/directory-admin";
import { groupMembersVisibilities, joinPolicies } from "@open-workspace/core/organization";
import type { GroupMembersVisibility, JoinPolicy, Member, Organization } from "@open-workspace/core/organization";
import { useId, useState } from "react";
import { capability, Failure, HeadsDialog, Heading, useAnswer, useDate, useReader, useRefusal } from "./shared";
import { useInvitationExpiry } from "./useDirectoryRevision";

/**
 * Account › Account settings: the organization's name, who may join it without being invited, and who sees a group's
 * members on its card (PE2, PEO-009). Letting in
 * everyone the deployment admits is the deployment administrators' choice; the others see it and cannot pick it.
 */
export default function Account() {
  const controlId = useId();
  const t = useT();
  const date = useDate();
  const reader = useReader(adminPrivilegeIds.organizationDirectoryManage);
  const refusal = useRefusal();
  const organization = useAnswer<Organization>("organization.organization.get");
  const seats = useAnswer<SeatOverview>("organization.seats.get");
  useInvitationExpiry(seats.answer, seats.reload);
  const [name, setName] = useState("");
  const [policy, setPolicy] = useState<JoinPolicy>("invitation");
  const [groupMembers, setGroupMembers] = useState<GroupMembersVisibility>("organization");
  const [failure, setFailure] = useState("");
  const [saved, setSaved] = useState(false);
  const [limited, setLimited] = useState(false);
  const [seatLimit, setSeatLimit] = useState(MAX_SEAT_LIMIT);
  const [seatEnforcement, setSeatEnforcement] = useState<SeatEnforcement>("hard");
  const [seatWarning, setSeatWarning] = useState(80);
  const [seatBusy, setSeatBusy] = useState(false);
  const [seatFailure, setSeatFailure] = useState("");
  const [seatSaved, setSeatSaved] = useState(false);
  const [previousOrganization, setPreviousOrganization] = useState<typeof organization.answer>();
  if (organization.answer !== previousOrganization) {
    setPreviousOrganization(organization.answer);
    if (organization.answer) {
      setName(organization.answer.name);
      setPolicy(organization.answer.joinPolicy);
      setGroupMembers(organization.answer.groupMembers ?? "organization");
    }
  }
  const [previousSeats, setPreviousSeats] = useState<typeof seats.answer>();
  const matchesPolicy = (overview: SeatOverview) =>
    (limited ? seatLimit : 0) === overview.limit &&
    seatEnforcement === overview.enforcement &&
    seatWarning === overview.warningPercent;
  if (seats.answer !== previousSeats) {
    setPreviousSeats(seats.answer);
    // Live utilization changes must not discard an administrator's unsaved policy.
    if (seats.answer && (!previousSeats || matchesPolicy(previousSeats))) {
      setLimited(seats.answer.limit > 0);
      setSeatLimit(seats.answer.limit || MAX_SEAT_LIMIT);
      setSeatEnforcement(seats.answer.enforcement);
      setSeatWarning(seats.answer.warningPercent);
    }
  }
  const seatChanged = seats.answer && !matchesPolicy(seats.answer);
  const changed =
    organization.answer &&
    (name.trim() !== organization.answer.name ||
      policy !== organization.answer.joinPolicy ||
      groupMembers !== (organization.answer.groupMembers ?? "organization"));

  return (
    <>
      <Heading title={t("organization.account.title")} lead={t("organization.account.lead")} />
      <Failure text={organization.failure} />
      {!organization.answer && !organization.failure && <LoadingBar />}
      {organization.answer && (
        <form
          className="og-card"
          onSubmit={(event) => {
            event.preventDefault();
            setFailure("");
            setSaved(false);
            const current = organization.answer!;
            capability<Organization>("organization.organization.update", {
              ...(name.trim() !== current.name ? { name: name.trim() } : {}),
              ...(policy !== current.joinPolicy ? { joinPolicy: policy } : {}),
              ...(groupMembers !== (current.groupMembers ?? "organization") ? { groupMembers } : {}),
            })
              .then(() => {
                setSaved(true);
                organization.reload();
              })
              .catch((error: unknown) => setFailure(refusal(error)));
          }}
        >
          <div className="ad-settings-group">
            <div className="ad-setting">
              <div className="ad-setting-head">
                <h3>{t("organization.account.name")}</h3>
                <p>{t("organization.account.nameLead")}</p>
              </div>
              <div className="ad-setting-body">
                <input
                  className="ad-input"
                  aria-label={t("organization.account.name")}
                  value={name}
                  disabled={!reader.administers}
                  maxLength={200}
                  onChange={(event) => setName(event.target.value)}
                  required
                />
                <p className="ad-hint">
                  {t("organization.account.created", { date: date(organization.answer.createdAt) })}
                </p>
              </div>
            </div>
            <div className="ad-setting">
              <div className="ad-setting-head">
                <h3>{t("organization.account.joining")}</h3>
                <p>{t("organization.account.joiningLead")}</p>
              </div>
              <fieldset className="ad-setting-body og-choices" disabled={!reader.administers}>
                <legend className="og-hidden">{t("organization.account.joining")}</legend>
                {joinPolicies.map((each) => (
                  <label aria-labelledby={controlId + "-join-" + each} key={each} className="og-choice">
                    <input
                      aria-labelledby={controlId + "-join-" + each}
                      type="radio"
                      name="join"
                      value={each}
                      checked={policy === each}
                      disabled={each === "anyone" && !reader.deployment}
                      onChange={() => setPolicy(each)}
                    />
                    <span id={controlId + "-join-" + each}>
                      <strong>{t(`organization.join.${each}`)}</strong>
                      <small>{t(`organization.join.${each}.lead`)}</small>
                    </span>
                  </label>
                ))}
              </fieldset>
            </div>
            <div className="ad-setting">
              <div className="ad-setting-head">
                <h3>{t("organization.account.groupMembers")}</h3>
                <p>{t("organization.account.groupMembersLead")}</p>
              </div>
              <fieldset className="ad-setting-body og-choices" disabled={!reader.administers}>
                <legend className="og-hidden">{t("organization.account.groupMembers")}</legend>
                {groupMembersVisibilities.map((each) => (
                  <label aria-labelledby={controlId + "-groupMembers-" + each} key={each} className="og-choice">
                    <input
                      aria-labelledby={controlId + "-groupMembers-" + each}
                      type="radio"
                      name="groupMembers"
                      value={each}
                      checked={groupMembers === each}
                      onChange={() => setGroupMembers(each)}
                    />
                    <span id={controlId + "-groupMembers-" + each}>
                      <strong>{t(`organization.groupMembers.${each}`)}</strong>
                      <small>{t(`organization.groupMembers.${each}.lead`)}</small>
                    </span>
                  </label>
                ))}
              </fieldset>
            </div>
          </div>
          {reader.administers && (
            <div className="og-form-actions">
              <Failure text={failure} />
              {saved && !changed && <output className="ad-hint">{t("organization.saved")}</output>}
              <button className="ad-button primary" disabled={!changed || !name.trim()}>
                {t("organization.save")}
              </button>
            </div>
          )}
        </form>
      )}

      {organization.answer?.headIds && (
        <BusinessHeads ids={organization.answer.headIds} onSaved={organization.reload} />
      )}

      {(organization.answer || organization.failure) && !seats.answer && !seats.failure && <LoadingBar />}
      {seats.answer && (
        <section className="og-section" aria-labelledby="og-seats-heading">
          <h2 id="og-seats-heading">{t("organization.seats.title")}</h2>
          <p className="ad-hint">{t("organization.seats.lead")}</p>
          <div className="og-card og-seat-summary">
            {seats.answer.limit === 0 ? (
              <strong>{t("organization.seats.unlimited", { active: seats.answer.activeSeats })}</strong>
            ) : (
              <>
                <div className="og-seat-bar-head">
                  <strong>
                    {t("organization.seats.usage", {
                      active: seats.answer.activeSeats,
                      limit: seats.answer.limit,
                      percent: seats.answer.utilizationPercent,
                    })}
                  </strong>
                  <span className={`ad-status og-seat-${seats.answer.status}`}>
                    {t(`organization.seats.status.${seats.answer.status}`)}
                  </span>
                </div>
                <progress
                  className="og-hidden"
                  aria-label={t("organization.seats.title")}
                  max={100}
                  value={Math.min(100, seats.answer.utilizationPercent)}
                />
                <div className="og-seat-meter" aria-hidden="true">
                  <div
                    className={`og-seat-fill og-seat-${seats.answer.status}`}
                    style={{ width: `${Math.min(100, seats.answer.utilizationPercent)}%` }}
                  />
                </div>
              </>
            )}
            <div className="og-seat-stats">
              {seats.answer.availableSeats !== null && (
                <span>{t("organization.seats.available", { count: seats.answer.availableSeats })}</span>
              )}
              <span>{t("organization.seats.suspended", { count: seats.answer.suspendedMembers })}</span>
              <span>{t("organization.seats.guests", { count: seats.answer.guests })}</span>
              <span>{t("organization.seats.pending", { count: seats.answer.pendingSeatInvitations })}</span>
            </div>
          </div>

          <form
            className="og-card"
            onSubmit={(event) => {
              event.preventDefault();
              setSeatBusy(true);
              setSeatFailure("");
              setSeatSaved(false);
              capability<SeatOverview>("organization.seats.update", {
                limit: limited ? seatLimit : 0,
                enforcement: seatEnforcement,
                warningPercent: seatWarning,
              })
                .then(() => {
                  setSeatSaved(true);
                  seats.reload();
                })
                .finally(() => setSeatBusy(false))
                .catch((error: unknown) => setSeatFailure(refusal(error)));
            }}
          >
            <div className="ad-settings-group">
              <label className="og-choice">
                <Checkbox
                  checked={limited}
                  disabled={!reader.administers || seatBusy}
                  onChange={(event) => setLimited(event.target.checked)}
                />
                <strong>{t("organization.seats.enable")}</strong>
              </label>
              {limited && (
                <>
                  <div className="ad-setting">
                    <div className="ad-setting-head">
                      <h3>{t("organization.seats.limitLabel")}</h3>
                      <p>{t("organization.seats.limitLead")}</p>
                    </div>
                    <div className="ad-setting-body">
                      <input
                        type="number"
                        className="ad-input"
                        aria-label={t("organization.seats.limitLabel")}
                        min={MIN_SEAT_LIMIT}
                        max={MAX_SEAT_LIMIT}
                        value={seatLimit}
                        disabled={!reader.administers || seatBusy}
                        onChange={(event) => setSeatLimit(Number(event.target.value))}
                        required
                      />
                    </div>
                  </div>
                  <div className="ad-setting">
                    <div className="ad-setting-head">
                      <h3>{t("organization.seats.enforcementLabel")}</h3>
                      <p>{t("organization.seats.enforcementLead")}</p>
                    </div>
                    <fieldset className="ad-setting-body og-choices" disabled={!reader.administers || seatBusy}>
                      <legend className="og-hidden">{t("organization.seats.enforcementLabel")}</legend>
                      {seatEnforcements.map((mode) => (
                        <label
                          aria-labelledby={controlId + "-seat-enforcement-" + mode}
                          key={mode}
                          className="og-choice"
                        >
                          <input
                            aria-labelledby={controlId + "-seat-enforcement-" + mode}
                            type="radio"
                            name="seat-enforcement"
                            value={mode}
                            checked={seatEnforcement === mode}
                            onChange={() => setSeatEnforcement(mode)}
                          />
                          <span id={controlId + "-seat-enforcement-" + mode}>
                            <strong>{t(`organization.seats.enforcement.${mode}`)}</strong>
                            <small>{t(`organization.seats.enforcement.${mode}.lead`)}</small>
                          </span>
                        </label>
                      ))}
                    </fieldset>
                  </div>
                  <div className="ad-setting">
                    <div className="ad-setting-head">
                      <h3>{t("organization.seats.warningLabel")}</h3>
                      <p>{t("organization.seats.warningLead")}</p>
                    </div>
                    <div className="ad-setting-body">
                      <input
                        type="number"
                        className="ad-input"
                        aria-label={t("organization.seats.warningLabel")}
                        min={MIN_SEAT_WARNING_PERCENT}
                        max={MAX_SEAT_WARNING_PERCENT}
                        value={seatWarning}
                        disabled={!reader.administers || seatBusy}
                        onChange={(event) => setSeatWarning(Number(event.target.value))}
                        required
                      />
                    </div>
                  </div>
                </>
              )}
            </div>
            {reader.administers && (
              <div className="og-form-actions">
                <Failure text={seatFailure} />
                {seatSaved && !seatChanged && <output className="ad-hint">{t("organization.saved")}</output>}
                <button type="submit" className="ad-button primary" disabled={!seatChanged || seatBusy}>
                  {t("organization.seats.save")}
                </button>
              </div>
            )}
          </form>
        </section>
      )}
    </>
  );
}

function BusinessHeads({ ids, onSaved }: { ids: string[]; onSaved: () => void }) {
  const t = useT();
  const { answer: members, failure } = useAnswer<Member[]>("organization.member.list");
  const [editing, setEditing] = useState(false);
  const people = new Map(members?.map((member) => [member.userId, member]));
  return (
    <section className="og-section" aria-labelledby="og-business-heads">
      <h2 id="og-business-heads">{t("organization.account.heads")}</h2>
      <p className="ad-hint">{t("organization.account.headsLead")}</p>
      <Failure text={failure} />
      {!members && !failure && <LoadingBar />}
      {members && (
        <div className="og-card ad-setting og-business-heads">
          <div className="ad-setting-head">
            {ids.length ? (
              <ul className="og-dept-heads">
                {ids.map((id) => {
                  const person = people.get(id);
                  return (
                    <li key={id} className="og-dept-head-chip">
                      <Avatar user={{ id, name: person?.name ?? id, picture: person?.picture }} size={24} />
                      <bdi>{person?.name ?? id}</bdi>
                    </li>
                  );
                })}
              </ul>
            ) : (
              t("organization.account.noHeads")
            )}
          </div>
          <button type="button" className="ad-button" onClick={() => setEditing(true)}>
            {t("organization.departments.manageHeads")}
          </button>
        </div>
      )}
      {editing && members && (
        <HeadsDialog
          title={t("organization.account.heads")}
          lead={t("organization.account.headsLead")}
          headIds={ids}
          members={members}
          onClose={() => setEditing(false)}
          save={async (headIds) => {
            await capability("organization.organization.update", { headIds, expectedHeadIds: ids });
            onSaved();
          }}
        />
      )}
    </section>
  );
}
