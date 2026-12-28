import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import type { RunView } from "@open-workspace/copilot-contracts";
import { useEffect, useRef, useState } from "react";

export function AgentVoicePlayer({ run }: { run: RunView }) {
  const t = useT();
  const player = useRef<HTMLAudioElement>(null);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const audio = player.current;
    return () => {
      if (audio?.src) {
        audio.pause();
        URL.revokeObjectURL(audio.src);
      }
    };
  }, [run.id]);

  async function listen() {
    const audio = player.current;
    if (busy || !audio) return;
    setBusy(true);
    setFailed(false);
    try {
      const note = await callCapability<{ audio: string; mediaType: string }>("copilot.agent.voice.get", {
        run: run.id,
      });
      if (player.current !== audio || !audio.isConnected) return;
      const bytes = Uint8Array.from(atob(note.audio), (c) => c.charCodeAt(0));
      audio.src = URL.createObjectURL(new Blob([bytes], { type: note.mediaType }));
      setLoaded(true);
      await audio.play();
    } catch {
      if (audio.isConnected) setFailed(true);
    } finally {
      if (audio.isConnected) setBusy(false);
    }
  }
  return (
    <div>
      {!loaded && (
        <button type="button" {...pendingButton(busy)} onClick={() => void listen()}>
          {t("copilot.voiceMessage.play")}
        </button>
      )}
      {/* oxlint-disable-next-line jsx-a11y/media-has-caption -- The synthesized agent reply is generated from the conversation text without timed cues. */}
      <audio ref={player} controls hidden={!loaded} aria-label={t("copilot.voiceMessage.play")} />
      {failed && <span role="alert">{t("copilot.voiceMessage.failed")}</span>}
    </div>
  );
}
