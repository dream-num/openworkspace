import type { RemoteTrack } from "./session.ts";

/** Match the desktop stage. Ignore short noises, keep the floor through a pause,
 * and leave the last speaker in view when the room falls silent. */
export function speakerTracker() {
  let leader: string | undefined;
  const voices = new Map<string, { since: number; last: number }>();
  return (now: number, remote: readonly RemoteTrack[]) => {
    for (const [id, voice] of voices) if (now - voice.last >= 900) voices.delete(id);
    for (const { producer, level } of remote) {
      if (producer.source !== "microphone" || producer.paused || !level || level() <= 0.03) continue;
      const id = producer.participant;
      const voice = voices.get(id);
      if (voice) voice.last = now;
      else voices.set(id, { since: now, last: now });
    }
    if (!leader || !voices.has(leader)) {
      for (const [id, voice] of voices) {
        if (voice.last - voice.since >= 800) {
          leader = id;
          break;
        }
      }
    }
    return leader;
  };
}
