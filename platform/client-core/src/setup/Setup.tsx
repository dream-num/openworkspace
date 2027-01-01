import type { Session } from "@open-workspace/core/api";
import { platformSteps, setupCapabilities, setupRoutes } from "@open-workspace/core/setup";
import type { SetupState, SetupStepView, SetupView } from "@open-workspace/core/setup";
import { useLayoutEffect, createElement, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { adminPages, setupStepAvailable, setupStepPages } from "../admin";
import { AuroraStage, BlurTitle, LazyHairlineStage, SpotlightSurface } from "../atmosphere";
import type { HairlineVariant } from "../atmosphere";
import { readCachedPack } from "../boot";
import { useBrand } from "../brand";
import { BrandHeadline } from "../BrandHeadline";
import { callCapability } from "../capabilities";
import { desktopRequest } from "../desktop";
import { translateText, useT } from "../i18n";
import { currentPack, installedPackDescriptors } from "../interface";
import { WorkspaceMark } from "../shell";
import { SignInField } from "../SignInCard";
import { TeamAccess, teamInvite, useDesktopTeam } from "../TeamAccess";
import { Button } from "../ui/Button";
import { Users } from "../ui/icons";
import { scheduleLoad, focusOnMount } from "../ui/lifecycle";
import { LoadingBar } from "../ui/LoadingBar";
import { Administrator } from "./Administrator";
import { stageSetupLanguage } from "./SetupLanguage";
import { stillness } from "./Typed";
import "./setup.css";

/*
 * The set-up pages (FR1; platform/client-core/DESIGN.md, "The set-up pages"). `#/setup/<link>` is what the terminal
 * printed: the link is taken out of the address at once and kept in this tab until the administrator's step takes it.
 * `#/setup` goes on where the organization stands, and `#/setup?step=<id>` opens one step. The steps are the server's;
 * each is drawn by its module's page, registered beside its Admin page, or else by what it declares.
 */

const ADMINISTRATOR = platformSteps.administrator;
const SETUP_TOKEN_KEY = "ow:setup:pending-token";
const TOKEN_PATTERN = /^[\w-]{20,100}$/;
type SetupAccess = { token: string } | "opened" | "rejected" | undefined;

/** Reads the set-up token from `#/setup/<link>` purely during render; cleared after commit (SET-051). */
function readLink(route: string): string | undefined {
  const prefix = "/setup/";
  if (!route.startsWith(prefix)) return undefined;
  const token = route.slice(prefix.length).split("?")[0] ?? "";
  return TOKEN_PATTERN.test(token) ? token : undefined;
}

// Retain only the public request through the administrator reload. The private link is consumed separately.
// Connecting still requires the normal consent screen and the desktop's proof of possession.
function desktopQuery(route: string) {
  if (window.location.hostname !== "127.0.0.1") return "";
  const query = new URLSearchParams(route.split("?")[1]);
  const request = desktopRequest(query);
  if (!request) return "";
  const { port, state, challenge } = request;
  const device = (query.get("device") ?? "").slice(0, 64);
  return "?" + new URLSearchParams({ port: String(port), state, challenge, device });
}
function readStoredToken(): string | undefined {
  try {
    const value = window.sessionStorage.getItem(SETUP_TOKEN_KEY) ?? undefined;
    return value && TOKEN_PATTERN.test(value) ? value : undefined;
  } catch {
    return undefined;
  }
}
function writeStoredToken(value: string) {
  if (value !== readStoredToken()) stageSetupLanguage();
  try {
    window.sessionStorage.setItem(SETUP_TOKEN_KEY, value);
  } catch {
    /* storage unavailable */
  }
}
function clearStoredToken() {
  try {
    window.sessionStorage.removeItem(SETUP_TOKEN_KEY);
  } catch {
    /* storage unavailable */
  }
}

/** A copied address has no proof of access. Accept only this server's full link, without navigating to it. */
function ResumeSetup({ rejected, resume }: { rejected: boolean; resume(token: string): void }) {
  const t = useT();
  const [link, setLink] = useState("");
  const [invalid, setInvalid] = useState(false);
  function submit() {
    const value = link.trim();
    const prefix = window.location.origin + "/#";
    const token = value.startsWith(prefix) ? readLink(value.slice(prefix.length)) : undefined;
    if (!token) return setInvalid(true);
    resume(token);
  }
  return (
    <form
      className="setup-step"
      autoComplete="off"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <BlurTitle as="h1" text={t("workspace.setup.resume")} />
      <p className="setup-lead">{t(rejected ? "workspace.setup.linkRejected" : "workspace.setup.resumeLead")}</p>
      <SignInField
        label={t("workspace.setup.fullLink")}
        type="password"
        autoComplete="off"
        value={link}
        onChange={(value) => {
          setLink(value);
          setInvalid(false);
        }}
      />
      {invalid && (
        <p role="alert" className="setup-error">
          {t("workspace.setup.invalidLink")}
        </p>
      )}
      <div className="setup-actions">
        <button className="primary" type="submit" disabled={!link.trim()}>
          {t("workspace.setup.continue")}
        </button>
      </div>
    </form>
  );
}

const asked = (route: string) => new URLSearchParams(route.split("?")[1] ?? "").get("step") ?? undefined;
const titleOf = (step: Pick<SetupStepView, "id" | "title">) =>
  translateText(`${step.id.split(".")[0]}.setup.${step.id.split(".")[1]}.title`, step.title);
const describe = (step: Pick<SetupStepView, "id" | "description">) =>
  translateText(`${step.id.split(".")[0]}.setup.${step.id.split(".")[1]}.description`, step.description);

/** Maps the active set-up step to its architectural isometric HairlineStage scene. */
function stageVariant(stepId?: string): HairlineVariant {
  if (!stepId) return "starter";
  if (stepId === platformSteps.administrator || stepId.startsWith("identity.")) return "profile";
  if (stepId === platformSteps.interface) return "features";
  if (stepId === platformSteps.connection) return "models";
  if (stepId === platformSteps.speech || stepId.includes("speech") || stepId.includes("voice")) return "speech";
  if (stepId === platformSteps.agent || stepId.includes("agent")) return "agent";
  if (stepId === platformSteps.features || stepId.includes("feature")) return "features";
  if (stepId.includes("skill")) return "skills";
  return "starter";
}

const isPersonalStep = (step: SetupStepView) =>
  step.id === platformSteps.agent ||
  step.id.startsWith("copilot.") ||
  step.id.includes("personal") ||
  step.id.includes("profile") ||
  step.id.includes("skill");

/** Keep the server checklist intact for Admin. The guided flow only shows relevant choices. */
function wizardSteps(list: SetupStepView[], modelReady: boolean, requested?: string) {
  const visible = list.filter(
    (step) => setupStepAvailable(step.id, modelReady) && (step.id !== platformSteps.agent || requested === step.id),
  );
  const layout = visible.find((step) => step.id === platformSteps.interface);
  return layout ? [layout, ...visible.filter((step) => step !== layout)] : visible;
}

export default function Setup({ route, who }: { route: string; who: Session | null }) {
  const t = useT();
  const product = useBrand()?.productName ?? t("workspace.brand.name");
  const [state, setState] = useState<SetupState | null>();
  const initialized = state?.administrator === true;
  const desktop = desktopQuery(route);
  const offersTeam = useDesktopTeam();
  const [sharing, setSharing] = useState(false);
  const [access, setAccess] = useState<SetupAccess>(() => {
    const token = readLink(route) ?? readStoredToken();
    return token ? { token } : undefined;
  });
  const resume = useCallback((token: string) => {
    writeStoredToken(token);
    setAccess({ token });
  }, []);
  useEffect(() => {
    const fromRoute = readLink(route);
    if (fromRoute && !initialized) {
      writeStoredToken(fromRoute);
    }
    if (route.startsWith("/setup/") && window.location.hash === "#" + route) {
      history.replaceState(null, "", `${window.location.pathname}${window.location.search}#/setup${desktop}`);
    }
  }, [route, initialized, desktop]);
  const [accessRoute, setAccessRoute] = useState(route);
  if (accessRoute !== route) {
    setAccessRoute(route);
    const token = readLink(route);
    if (token && !initialized) setAccess({ token });
  }
  const [view, setView] = useState<SetupView | null>();
  const requested = asked(route);
  const [current, setCurrent] = useState(requested);
  const [layout, setLayout] = useState<{ save(workspace: string): Promise<void> }>();
  const [alive, setAlive] = useState(false);
  const [turn, setTurn] = useState(0);
  const latestTurn = useRef(0);
  useLayoutEffect(() => {
    latestTurn.current = turn;
  }, [turn]);
  const [helpOpen, setHelpOpen] = useState(false);
  const Help = adminPages().find((page) => page.setupHelp)?.Page;
  const pages = useMemo(() => setupStepPages(), []);
  const principal = who?.principal ?? undefined;

  const read = useCallback(async () => {
    const answer = await fetch(setupRoutes.state, { cache: "no-store" }).then(
      (response) => (response.ok ? (response.json() as Promise<SetupState>) : null),
      () => null,
    );
    setState(answer);
    if (answer?.administrator) {
      clearStoredToken();
      setAccess(undefined);
      if (principal) {
        const listed = await callCapability<SetupView>(setupCapabilities.get.id, {}).catch(() => null);
        setView(listed);
        return listed;
      }
    }
    return null;
  }, [principal]);
  useEffect(
    () =>
      scheduleLoad(() => {
        void read();
      }),
    [read],
  );

  // Keep the account form mounted after a successful exchange, without retaining the link.
  function settleLink(result: "opened" | "rejected") {
    clearStoredToken();
    setAccess(result);
    // Another tab may already have finished setup.
    if (result === "rejected") void read();
  }

  const holder = Boolean(principal && state && !state.administrator);
  const modelReady = alive || Boolean(who?.modelsConfigured);
  const declared: SetupStepView[] =
    view?.steps ??
    (state?.steps ?? []).map((step) => ({
      ...step,
      capabilities: [],
      module: step.id.split(".")[0],
      state: layout && step.id === platformSteps.interface ? "done" : "todo",
      waitingFor: [],
    }));
  const steps = wizardSteps(declared, modelReady, current);
  const picker = pages.get(platformSteps.interface);
  const chooseLayout =
    !state?.administrator && !layout && !holder && picker && steps.some((step) => step.id === platformSteps.interface);
  const open =
    state && !state.administrator
      ? chooseLayout
        ? platformSteps.interface
        : ADMINISTRATOR
      : current && steps.some((step) => step.id === current)
        ? current
        : steps.find((step) => step.state === "todo" && !step.waitingFor.length)?.id;
  const shown = steps.find((step) => step.id === open);

  const openStep = useCallback((id: string) => {
    setCurrent(id);
    latestTurn.current++;
    setTurn((value) => value + 1);
  }, []);

  const [lastRequested, setLastRequested] = useState(requested);
  if (lastRequested !== requested) {
    setLastRequested(requested);
    if (requested) {
      setCurrent(requested);
      setTurn((value) => value + 1);
    }
  }

  /** Turns to the next step: the leaving one fades, the coming one follows (SET-027); at once with reduced motion. */
  const next = useCallback(
    async (after?: string) => {
      const fresh = await read();
      if (!fresh) return;
      const listed = wizardSteps(fresh.steps, modelReady);
      // This step can finish saving after the administrator has already opened another one.
      if (turn !== latestTurn.current) return;
      const from = listed.findIndex((step) => step.id === after);
      const coming = listed.slice(from + 1).find((step) => step.state === "todo" && !step.waitingFor.length);
      openStep(coming?.id ?? "");
      if (!stillness()) window.scrollTo({ top: 0 });
    },
    [read, turn, openStep, modelReady],
  );
  const finishAdministrator = useCallback(
    async (workspace: string) => {
      // The account is complete. If the layout save fails, reopen its normal authenticated editor.
      let target = "#/setup" + desktop;
      try {
        await layout?.save(workspace);
      } catch {
        target += `${desktop ? "&" : "?"}step=${platformSteps.interface}`;
      }
      // Signed in as the administrator now: the page starts over with the session, where the set-up goes on.
      window.location.replace(`${window.location.pathname}${target}`);
      window.location.reload();
    },
    [layout, desktop],
  );
  const later = (step: SetupStepView) => async () => {
    await callCapability(setupCapabilities.defer.id, { step: step.id });
    await next(step.id);
  };

  if (state === undefined)
    return (
      <main className="setup">
        <AuroraStage intensity="subtle" />
        <LoadingBar label={t("workspace.setup.opening")} />
      </main>
    );
  if (state === null)
    return (
      <main className="setup" role="alert">
        <AuroraStage intensity="subtle" />
        {t("workspace.setup.unavailable")}
      </main>
    );
  // Before the administrator exists, only whoever opened the link has a session: that is who goes on (SET-002).
  const cachedPack = readCachedPack(installedPackDescriptors(), principal?.workspace?.id);
  const packChanged = Boolean(
    cachedPack &&
    currentPack()?.id &&
    cachedPack !== currentPack()?.id &&
    !new URLSearchParams(window.location.search).get("pack"),
  );
  const openTarget = (hash: string) => {
    if (packChanged) {
      // Leave the hash empty for the workspace home so the newly selected pack's default landing route takes effect.
      window.history.replaceState(
        null,
        "",
        hash === "#/" ? window.location.pathname : `${window.location.pathname}${hash}`,
      );
      window.location.reload();
      return;
    }
    window.location.assign(`${window.location.pathname}${hash}`);
  };
  const openWorkspace = () => openTarget("#/");
  let body;
  if (!state.administrator && !holder && (!access || access === "rejected")) {
    body = <ResumeSetup rejected={access === "rejected"} resume={resume} />;
  } else if (chooseLayout && picker && shown) {
    const Picker = picker;
    body = (
      <Suspense fallback={<LoadingBar label={t("workspace.setup.opening")} />}>
        {/* oxlint-disable-next-line react/refs -- The registered step receives navigation callbacks that access refs only after activation. */}
        {createElement(Picker, {
          step: shown,
          done: () => openStep(ADMINISTRATOR),
          alive: () => setAlive(true),
          prepareLayout: (save) => setLayout({ save }),
        })}
      </Suspense>
    );
  } else if (!state.administrator) {
    body = (
      <Administrator
        token={typeof access === "object" ? access.token : undefined}
        begun={holder}
        showLanguage={!layout}
        done={finishAdministrator}
        onLinkSettled={settleLink}
        known={{
          ...(principal && principal.user.name !== "Set-up" ? { name: principal.user.name } : {}),
          ...(principal?.workspace?.name ? { organization: principal.workspace.name } : {}),
        }}
      />
    );
  } else if (!principal) {
    body = (
      <section className="setup-step">
        <BlurTitle as="h1" text={t("workspace.setup.signIn")} />
        <div className="setup-actions">
          <a className="primary" href="#/">
            {t("workspace.signIn")}
          </a>
        </div>
      </section>
    );
  } else if (
    view === null ||
    (view &&
      !principal.scopes.includes("admin") &&
      principal.workspace?.role !== "owner" &&
      principal.workspace?.role !== "admin")
  ) {
    body = (
      <section className="setup-step">
        <BlurTitle as="h1" text={t("workspace.setup.notAdministrator")} />
        <div className="setup-actions">
          <button type="button" className="primary" onClick={openWorkspace}>
            {t("workspace.setup.open")}
          </button>
        </div>
      </section>
    );
  } else if (!view) {
    body = <LoadingBar label={t("workspace.setup.opening")} />;
  } else if (!shown) {
    const waiting = steps.filter((step) => step.state === "later" || step.state === "todo").length;
    body = (
      <section className="setup-step">
        <BlurTitle as="h1" text={t("workspace.setup.finishedTitle")} />
        <p className="setup-lead">
          {waiting ? t("workspace.setup.leftLead", { count: waiting }) : t("workspace.setup.finishedLead")}
        </p>
        {adminPages().map(
          ({ id, setupCompletion: Complete }) =>
            Complete && (
              <Suspense
                key={JSON.stringify([id, principal.user.id, principal.workspace?.id])}
                fallback={<LoadingBar />}
              >
                <Complete servicesOff={who?.servicesOff} />
              </Suspense>
            ),
        )}
        <div className="setup-actions">
          {!desktop && (
            <a
              href="#/onboarding"
              onClick={
                packChanged
                  ? (event) => {
                      event.preventDefault();
                      openTarget("#/onboarding");
                    }
                  : undefined
              }
            >
              {t(modelReady ? "workspace.setup.personalize" : "workspace.setup.personalizeProfile")}
            </a>
          )}
          {desktop && (
            <button type="button" onClick={openWorkspace}>
              {t("workspace.setup.open")}
            </button>
          )}
          <button
            type="button"
            className="primary"
            ref={focusOnMount}
            onClick={() => openTarget(desktop ? "#/desktop" + desktop : "#/")}
          >
            {t(desktop ? "workspace.desktop.open" : "workspace.setup.open")}
          </button>
        </div>
        {offersTeam &&
          principal.scopes.includes("admin") &&
          adminPages().some((entry) => teamInvite.startsWith(`#/admin/p/${entry.id}/`)) && (
            <div className="ow-team-setup">
              <Button variant="text" icon={Users} onClick={() => setSharing(true)}>
                {t("workspace.teamAccess.invite")}
              </Button>
              {sharing && (
                <TeamAccess
                  onClose={() => setSharing(false)}
                  onInvite={() => {
                    setSharing(false);
                    window.open(teamInvite, "_blank", "noopener");
                  }}
                />
              )}
            </div>
          )}
      </section>
    );
  } else {
    const Step = pages.get(shown.id);
    const deferrable = !shown.required;
    body = Step ? (
      <Suspense fallback={<LoadingBar label={t("workspace.setup.opening")} />}>
        {/* oxlint-disable-next-line react/refs -- The registered step receives navigation callbacks that access refs only after activation. */}
        {createElement(Step, {
          step: shown,
          stayInSetup: Boolean(desktop),
          done: () => void next(shown.id),
          alive: () => setAlive(true),
          ...(deferrable ? { later: later(shown) } : {}),
        })}
      </Suspense>
    ) : (
      <section className="setup-step">
        <BlurTitle as="h1" text={titleOf(shown)} />
        <p className="setup-lead">{describe(shown)}</p>
        <p>{t("workspace.setup.byCapabilities")}</p>
        <ul className="setup-capabilities">
          {shown.capabilities.map((id) => (
            <li key={id}>
              <code>{id}</code>
            </li>
          ))}
        </ul>
        <div className="setup-actions">
          {deferrable && (
            <button type="button" onClick={() => void later(shown)()}>
              {t("workspace.setup.later")}
            </button>
          )}
          <button type="button" className="primary" onClick={() => void next(shown.id)}>
            {t("workspace.setup.next")}
          </button>
        </div>
      </section>
    );
  }

  const named = (step: SetupStepView) =>
    step.id === ADMINISTRATOR ? t("workspace.setup.administrator.title") : titleOf(step);
  const label = (step: SetupStepView) =>
    step.state === "done"
      ? t("workspace.setup.state.done")
      : step.state === "later"
        ? t("workspace.setup.state.later")
        : step.state === "dismissed"
          ? t("workspace.setup.state.dismissed")
          : step.waitingFor.length
            ? t("workspace.setup.state.waiting")
            : t("workspace.setup.state.todo");
  const stepClass = (step: SetupStepView) =>
    step.state === "done"
      ? "setup-done"
      : step.state === "later"
        ? "setup-step-later"
        : step.waitingFor.length
          ? "setup-step-waiting"
          : undefined;

  const canAsk = Boolean(Help && view && modelReady);
  const showingHelp = canAsk && helpOpen;

  const workspaceSteps = steps.filter((step) => !isPersonalStep(step));
  const personalSteps = steps.filter(isPersonalStep);
  const tracks = [
    ...(workspaceSteps.length
      ? [{ id: "workspace", label: "workspace.setup.track.workspace", steps: workspaceSteps }]
      : []),
    ...(personalSteps.length
      ? [{ id: "personal", label: "workspace.setup.track.personal", steps: personalSteps }]
      : []),
  ];
  const totalSteps = steps.length;
  const doneSteps = steps.filter((step) => step.state !== "todo").length;
  const progress = totalSteps > 0 ? doneSteps / totalSteps : 0;
  const openIndex = Math.max(
    0,
    steps.findIndex((step) => step.id === open),
  );
  const stepCode = `${String(openIndex + 1).padStart(2, "0")} / ${String(Math.max(1, totalSteps)).padStart(2, "0")}`;
  const activeTrackLabel =
    shown && isPersonalStep(shown) ? "workspace.setup.track.personal" : "workspace.setup.track.workspace";

  return (
    <main className={`setup${alive ? " setup-alive" : ""}`}>
      <AuroraStage alive={alive} intensity={alive ? "vivid" : "subtle"} />
      <div className="setup-frame">
        <nav className="setup-rail" aria-label={t("workspace.setup.steps")}>
          <div className="setup-rail-bar">
            <div className="setup-rail-head">
              <WorkspaceMark size={28} />
              <p className="setup-product">{t("workspace.setup.title", { product })}</p>
            </div>
            <div className="setup-tracks">
              {tracks.map((track) => (
                <div className="setup-track" key={track.id}>
                  {tracks.length > 1 && <p className="setup-track-label">{t(track.label)}</p>}
                  <ol>
                    {track.steps.map((step) => {
                      const index = steps.findIndex((entry) => entry.id === step.id) + 1;
                      const title = named(step);
                      const clickable = Boolean(view && step.state !== "dismissed" && step.id !== ADMINISTRATOR);
                      const content = (
                        <>
                          <span className="setup-step-dot" aria-hidden="true">
                            {step.state === "done" ? (
                              <svg width="10" height="10" viewBox="0 0 12 12" fill="none">
                                <path
                                  d="M2.2 6.2 4.8 8.8 9.8 3.4"
                                  stroke="currentColor"
                                  strokeWidth="1.9"
                                  strokeLinecap="round"
                                  strokeLinejoin="round"
                                />
                              </svg>
                            ) : (
                              index
                            )}
                          </span>
                          <span className="setup-step-meta">{title}</span>
                        </>
                      );
                      const status = label(step);
                      return (
                        <li
                          key={step.id}
                          className={stepClass(step)}
                          aria-current={step.id === open ? "step" : undefined}
                          // oxlint-disable-next-line jsx-a11y/role-supports-aria-props -- aria-description is a global ARIA attribute and supplies extra context without changing the accessible name.
                          aria-description={status}
                          data-tip={`${index}. ${title} · ${status}`}
                        >
                          {clickable ? (
                            <button
                              type="button"
                              onClick={() => {
                                setHelpOpen(false);
                                openStep(step.id);
                              }}
                            >
                              {content}
                            </button>
                          ) : (
                            <span>{content}</span>
                          )}
                        </li>
                      );
                    })}
                  </ol>
                </div>
              ))}
            </div>
            {totalSteps > 0 && (
              <div className="setup-progress">
                <small>{t("workspace.setup.progress", { done: doneSteps, total: totalSteps })}</small>
                <div className="setup-progress-track" aria-hidden="true">
                  <span className="setup-progress-fill" style={{ transform: `scaleX(${progress})` }} />
                </div>
              </div>
            )}
          </div>
        </nav>
        <div className="setup-stage">
          <aside className="setup-hero" aria-label={t("workspace.brand.showcaseLabel", { product })}>
            <p className="setup-hero-kicker">
              <span>{stepCode}</span>
              <span aria-hidden="true">·</span>
              <span>{t(activeTrackLabel)}</span>
            </p>
            <BrandHeadline className="setup-hero-title" />
            <p className="setup-hero-lead">{t("workspace.brand.positioning")}</p>
            <div className="setup-rail-stage" aria-hidden="true">
              <LazyHairlineStage variant={stageVariant(open)} alive={alive} />
            </div>
            <ul className="setup-hero-pillars">
              <li>{t("workspace.brand.pillar.record")}</li>
              <li>{t("workspace.brand.pillar.context")}</li>
              <li>{t("workspace.brand.pillar.sovereign")}</li>
            </ul>
          </aside>
          <div className="setup-content">
            {!window.isSecureContext && (
              <p className="setup-note" role="note">
                {t("workspace.setup.insecureMedia")}{" "}
                <a href="#/admin/p/console.https">{t("workspace.setup.insecureMediaLink")}</a>
              </p>
            )}
            {canAsk && (
              <div className="setup-tabs" role="tablist" aria-label={t("workspace.setup.title", { product })}>
                {(["steps", "help"] as const).map((tab) => {
                  const selected = (tab === "help") === showingHelp;
                  return (
                    <button
                      type="button"
                      role="tab"
                      key={tab}
                      id={`setup-tab-${tab}`}
                      aria-controls={`setup-panel-${tab}`}
                      tabIndex={selected ? 0 : -1}
                      aria-selected={selected}
                      onClick={() => setHelpOpen(tab === "help")}
                      onKeyDown={(event) => {
                        if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
                        event.preventDefault();
                        const help = event.key === "End" || (event.key !== "Home" && tab === "steps");
                        setHelpOpen(help);
                        document.getElementById(`setup-tab-${help ? "help" : "steps"}`)?.focus();
                      }}
                    >
                      {t(tab === "steps" ? "workspace.setup.tabSteps" : "workspace.setup.tabHelp")}
                    </button>
                  );
                })}
              </div>
            )}
            <div
              id="setup-panel-steps"
              role={canAsk ? "tabpanel" : undefined}
              aria-labelledby={canAsk ? "setup-tab-steps" : undefined}
              hidden={showingHelp}
            >
              <div className="setup-page" key={`${open ?? "end"}:${turn}`}>
                <SpotlightSurface className="setup-spotlight">{body}</SpotlightSurface>
              </div>
            </div>
            {canAsk && Help && (
              <div id="setup-panel-help" role="tabpanel" aria-labelledby="setup-tab-help" hidden={!showingHelp}>
                {showingHelp && (
                  <Suspense fallback={<LoadingBar label={t("workspace.setup.opening")} />}>
                    <Help route="" />
                  </Suspense>
                )}
              </div>
            )}
          </div>
        </div>
      </div>
    </main>
  );
}
