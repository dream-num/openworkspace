import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Video } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { MEETING_CODE } from "@open-workspace/core/meeting-code";
import { Suspense, useEffect, useState } from "react";

export function MeetingAttachment({
  id,
  compact = false,
  start,
  end,
}: {
  id: string;
  compact?: boolean;
  start?: string;
  end?: string;
}) {
  const t = useT();
  const [code, setCode] = useState<string | null>();
  useEffect(() => {
    let active = true;
    // The attachment identifies a native meeting. Its permitted room is resolved by Meet itself.
    void callCapability<{ meeting: { code: string } }>("meet.meeting.get", { meeting: id }).then(
      ({ meeting }) => {
        if (active) setCode(MEETING_CODE.test(meeting.code) ? meeting.code : null);
      },
      () => {
        if (active) setCode(null);
      },
    );
    return () => {
      active = false;
    };
  }, [id]);
  if (code === undefined) return <LoadingBar label={t("calendar.meetingLoading")} />;
  if (!code) return <span>{t("calendar.meetingUnavailable")}</span>;
  const link = (
    <Button variant="tonal" icon={Video} href={`#/meet/${code}`}>
      {t("calendar.openMeeting")}
    </Button>
  );
  const Minutes = appById("meet")?.MeetingMinutes;
  return compact ? (
    link
  ) : (
    <div className="cal-meet-detail">
      {link}
      <span className="cal-muted">{code}</span>
      {Minutes && (
        <Suspense fallback={null}>
          <Minutes key={id} meeting={id} start={start} end={end} />
        </Suspense>
      )}
    </div>
  );
}
