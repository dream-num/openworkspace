import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Users } from "@open-workspace/client-core/ui/icons";
import { Select } from "@open-workspace/client-core/ui/Select";
import type { MeetingAccess } from "@open-workspace/core/call-after-meeting";
import type { MeetingSummary } from "@open-workspace/core/call-artifacts";
import { createContext, useContext, useState } from "react";
import { createPortal } from "react-dom";

export function MeetingScope({
  value,
  transcriptOnly,
  disabled,
  onChange,
}: {
  value: MeetingAccess;
  transcriptOnly?: boolean;
  disabled: boolean;
  onChange(value: MeetingAccess): void;
}) {
  const t = useT();
  return (
    <Select
      label={t("meet.minutes.scope")}
      value={value}
      disabled={disabled}
      onChange={(event) => onChange(event.target.value === "replay" ? "replay" : "minutes")}
    >
      <option value="replay">{t(transcriptOnly ? "meet.minutes.withTranscript" : "meet.minutes.withReplay")}</option>
      <option value="minutes">{t("meet.minutes.only")}</option>
    </Select>
  );
}

// The full reader owns the heading. Embedded summaries have no tabs or separate heading.
export const MeetingShareTarget = createContext<HTMLElement | null | undefined>(undefined);

interface ShareProps {
  minutes: MeetingSummary;
  transcriptOnly: boolean;
  refresh(): void;
}
export function MeetingShare({ disabled, ...props }: ShareProps & { disabled: boolean }) {
  const t = useT();
  const target = useContext(MeetingShareTarget);
  const [open, setOpen] = useState(false);
  const action = (
    <>
      <Button icon={Users} variant="tonal" disabled={disabled} onClick={() => setOpen(true)}>
        {t("workspace.share")}
      </Button>
      {open && <EvidenceAccess {...props} onClose={() => setOpen(false)} />}
    </>
  );
  return target === undefined ? action : target && createPortal(action, target);
}

function EvidenceAccess({ minutes, transcriptOnly, refresh, onClose }: ShareProps & { onClose(): void }) {
  const t = useT();
  const [scope, setScope] = useState<MeetingAccess>("replay");
  const [person, setPerson] = useState<{ id: string; name: string }>();
  const [busy, setBusy] = useState(false),
    [problem, setProblem] = useState(""),
    [notice, setNotice] = useState("");
  const current =
    person && (minutes.you?.minutesViewers?.includes(person.id) || minutes.you?.replayViewers?.includes(person.id));
  async function change(shared: boolean) {
    if (!person || busy) return;
    setBusy(true);
    setProblem("");
    setNotice("");
    try {
      await callCapability("minutes.summary.share", {
        summary: minutes.id,
        expectedRevision: minutes.revision,
        user: person.id,
        shared,
        scope,
      });
      refresh();
      setNotice(
        t(shared ? "meet.minutes.sharedScope" : "meet.minutes.evidenceRemoved", {
          name: person.name,
          scope: t(
            scope === "minutes"
              ? "meet.minutes.only"
              : transcriptOnly
                ? "meet.minutes.withTranscript"
                : "meet.minutes.withReplay",
          ),
        }),
      );
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Dialog className="mr-share-dialog" title={t("meet.minutes.shareTitle")} onClose={onClose}>
      <MeetingScope
        value={scope}
        transcriptOnly={transcriptOnly}
        disabled={busy}
        onChange={(value) => {
          setScope(value);
          setNotice("");
          setProblem("");
        }}
      />
      <PeoplePicker
        kinds={["person"]}
        disabled={busy}
        label={t("meet.minutes.evidenceEmployee")}
        placeholder={t("meet.minutes.evidenceEmployee")}
        floating
        searchOnFocus={false}
        onValueChange={() => {
          setPerson(undefined);
          setNotice("");
          setProblem("");
        }}
        onPick={(entry) => {
          setPerson(entry);
          setNotice("");
          setProblem("");
        }}
      />
      {person && (
        <div className="mr-share-person">
          <PersonChip id={person.id} name={person.name} />
          {current && (
            <Button variant="text" disabled={busy} onClick={() => void change(false)}>
              {t("meet.minutes.unshareEvidence", { name: person.name })}
            </Button>
          )}
        </div>
      )}
      {problem && <p role="alert">{problem}</p>}
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      <div className="mr-share-buttons">
        <Button variant="text" onClick={onClose}>
          {t("meet.close")}
        </Button>
        {person && (
          <Button variant="filled" disabled={busy} onClick={() => void change(true)}>
            {t("meet.minutes.shareEvidence", { name: person.name })}
          </Button>
        )}
      </div>
    </Dialog>
  );
}
