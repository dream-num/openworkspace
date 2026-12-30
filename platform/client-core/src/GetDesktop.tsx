import type { Session } from "@open-workspace/core/api";
import { desktopRoutes, desktopWorkspaceLink } from "@open-workspace/core/desktop";
import type { DesktopPackage } from "@open-workspace/core/desktop";
import { desktopOfferCapabilities } from "@open-workspace/core/desktop-offer";
import type { DesktopOffer } from "@open-workspace/core/desktop-offer";
import { useEffect, useState } from "react";
import { useBrand } from "./brand";
import { callCapability } from "./capabilities";
import { desktopAddress, desktopHere, DesktopRefused } from "./desktop";
import { formatSize } from "./FileDetails";
import { useT } from "./i18n";
import { InterfaceLanguage } from "./InterfaceLanguage";
import { hasWorkspaceAccounts } from "./self-identity";
import { serverStatus, workspaceOrigin } from "./server";
import { WorkspaceMark } from "./shell";
import { Button } from "./ui/Button";
import { CopyLinkButton } from "./ui/CopyLinkButton";
import { CircleAlert, Download } from "./ui/icons";
import { LoadingBar } from "./ui/LoadingBar";
import "./desktop-entry.css";

/*
 * Where a person gets the desktop client (DT9; apps/desktop/DESIGN.md, "Giving the client out"), signed in or not:
 * install the package for the computer they are at, then open the client, which this page tells the workspace. The
 * packages are those of this workspace's own release, so that the client and the server speak the same protocol.
 */

/** A package's name for people. Which chip a Mac has is not always told, so both are named. */
const label = (entry: DesktopPackage) =>
  `workspace.desktop.for.${entry.system}.${entry.system === "linux" ? (entry.kind === "deb" ? "deb" : "archive") : entry.arch}`;

type Found = Awaited<ReturnType<typeof desktopHere>> & { allowed: boolean; address: string };

export default function GetDesktop({ who }: { who: Session | null }) {
  const t = useT();
  const product = useBrand()?.productName ?? t("workspace.brand.name");
  const [found, setFound] = useState<Found>();
  const [opened, setOpened] = useState(false);
  const [error, setError] = useState<string>();
  // Without a sign-in to hand over, the client learns the address alone and shows its own way to sign in.
  const signedIn = Boolean(hasWorkspaceAccounts(who) && who?.principal?.workspace);

  useEffect(() => {
    let shown = true;
    void Promise.all([
      desktopHere(),
      signedIn
        ? callCapability<DesktopOffer>(desktopOfferCapabilities.get.id, {}).then(
            (offer) => offer.allowed,
            () => true,
          )
        : true,
      serverStatus(),
    ]).then(([here, allowed]) => {
      if (shown) setFound({ ...here, allowed, address: workspaceOrigin() });
    });
    return () => {
      shown = false;
    };
  }, [signedIn]);

  async function handOver() {
    setError(undefined);
    try {
      window.location.assign(await desktopAddress(who!, { approve: true, open: "#/" }));
      setOpened(true);
    } catch (failure) {
      setError(failure instanceof DesktopRefused ? failure.text : "workspace.desktop.failed");
    }
  }

  if (!found)
    return (
      <main>
        <LoadingBar />
      </main>
    );
  const { packages, here, system, allowed, address } = found;
  const others = packages.filter((entry) => entry !== here);
  const missing = !allowed ? "workspace.desktop.off" : !packages.length ? "workspace.desktop.none" : undefined;
  const list = (
    <ul className="get-desktop-others">
      {others.map((entry) => (
        <li key={entry.name}>
          <a href={`${desktopRoutes.packages}/${entry.name}`} download>
            <Download size={18} />
            <span>{t(label(entry))}</span>
            <span className="get-desktop-size">{formatSize(entry.size)}</span>
          </a>
        </li>
      ))}
    </ul>
  );
  return (
    <main className="sign-in">
      <div className="sign-in-card consent">
        <div>
          <WorkspaceMark size={48} />
          <h1>{t("workspace.desktop.get")}</h1>
          <p>{t("workspace.desktop.getLead", { product })}</p>
        </div>
        <div className="get-desktop">
          {missing ? (
            <p>
              <output>{t(missing)}</output>
            </p>
          ) : (
            <>
              <ol className="get-desktop-steps">
                <li>
                  <h2>{t("workspace.desktop.stepInstall")}</h2>
                  {here ? (
                    <Button variant="filled" href={`${desktopRoutes.packages}/${here.name}`} download icon={Download}>
                      {t(label(here))}
                      <span className="get-desktop-size">{formatSize(here.size)}</span>
                    </Button>
                  ) : (
                    list
                  )}
                  <p>{t("workspace.desktop.install")}</p>
                </li>
                <li>
                  <h2>{t("workspace.desktop.stepOpen")}</h2>
                  {/* A phone has no client to open: the address below is for the computer beside it. */}
                  {system &&
                    (signedIn ? (
                      <Button variant="outlined" onClick={() => void handOver()}>
                        {t("workspace.desktop.openApp")}
                      </Button>
                    ) : (
                      <Button variant="outlined" href={desktopWorkspaceLink(address)} onClick={() => setOpened(true)}>
                        {t("workspace.desktop.openApp")}
                      </Button>
                    ))}
                  {error ? (
                    <p className="sign-in-error" role="alert">
                      <CircleAlert size={16} />
                      {t(error)}
                    </p>
                  ) : opened ? (
                    <output>{t("workspace.desktop.opening")}</output>
                  ) : (
                    <p>{t(signedIn ? "workspace.desktop.signsIn" : "workspace.desktop.signsInThere")}</p>
                  )}
                  <div className="get-desktop-address">
                    <span>{t("workspace.desktop.address")}</span>
                    <span className="get-desktop-typed">
                      <bdi>{address}</bdi>
                      <CopyLinkButton url={address} onCopy={() => navigator.clipboard.writeText(address)} />
                    </span>
                  </div>
                </li>
              </ol>
              {here && others.length > 0 && (
                <section>
                  <h2>{t("workspace.desktop.others")}</h2>
                  {list}
                </section>
              )}
            </>
          )}
        </div>
      </div>
      <footer className="sign-in-foot">
        {!who?.principal && <InterfaceLanguage />}
        <a className="sign-in-foot-link" href="#/">
          {t(who?.principal ? "workspace.account.backToWorkspace" : "workspace.account.backToSignIn")}
        </a>
      </footer>
    </main>
  );
}
