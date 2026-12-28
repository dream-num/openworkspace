import { useT } from "@open-workspace/client-core/i18n";
import { useSyncExternalStore } from "react";
import { noiseAvailable } from "./call/noise";
import type { NoisePreference, ReplaceMicrophone } from "./call/noise";

export function NoiseCancellation({
  preference,
  track,
  replace,
  busy,
  menu,
  onPersist,
}: {
  preference: NoisePreference;
  track?: MediaStreamTrack;
  replace: ReplaceMicrophone;
  busy?: boolean;
  menu?: boolean;
  onPersist?: (value: boolean) => void;
}) {
  const t = useT();
  const state = useSyncExternalStore(preference.subscribe, preference.state);
  const supported = noiseAvailable(!!navigator.mediaDevices?.getSupportedConstraints?.().noiseSuppression, track);
  const checked = track ? track.getSettings?.().noiseSuppression === true : supported && state.preferred;
  return (
    <div className="meet-noise">
      <label>
        <input
          type="checkbox"
          role={menu ? "menuitemcheckbox" : undefined}
          checked={checked}
          disabled={!supported || busy || state.pending}
          onChange={(event) => {
            const next = event.target.checked;
            void preference.set(next, track, replace);
            onPersist?.(next);
          }}
        />
        {t("meet.devices.noise")}
      </label>
      {!supported && <span>{t("meet.devices.noiseUnavailable")}</span>}
      {state.failed && (
        <span>
          <output>{t("meet.devices.noiseRefused")}</output>
        </span>
      )}
    </div>
  );
}
