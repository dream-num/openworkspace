import { useEffect, useState } from "react";
import { desktopHere, inDesktop } from "./desktop";
import { useFormFactor } from "./formFactor";
import { useT } from "./i18n";
import "./desktop-entry.css";

/** The quiet way to the desktop client at the foot of the sign-in page, on a computer this workspace has one for. */
export function DesktopLink() {
  const t = useT();
  const phone = useFormFactor() === "mobile";
  const [there, setThere] = useState(false);
  useEffect(() => {
    if (inDesktop()) return;
    let shown = true;
    void desktopHere().then(({ here }) => {
      if (shown) setThere(Boolean(here));
    });
    return () => {
      shown = false;
    };
  }, []);
  return there && !phone ? (
    <a className="sign-in-foot-link" href="#/desktop">
      {t("workspace.desktop.download")}
    </a>
  ) : null;
}
