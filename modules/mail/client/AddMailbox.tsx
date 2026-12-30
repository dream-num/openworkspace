import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Mail, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type {
  Mailbox,
  MailConnectOption,
  MailSecurity,
  MailServerAddress,
  MailSharedCandidate,
} from "@open-workspace/mail-contracts";
import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { mailApi } from "./api";
import { PortField, validPort } from "./PortField";
import {
  detectMailBrand,
  IMAP_PREVIEW_BRANDS,
  IMAP_PROVIDER_PRESETS,
  mailBrandLabelKey,
  presetForAddress,
  workMailProvider,
} from "./provider-brands";
import type { MailImapPreset } from "./provider-brands";
import { MailProviderMark } from "./ProviderMark";

/*
 * Adding a mailbox one already has (E3; MAIL-007, MAIL-025): Gmail and Microsoft 365 by signing in there through the
 * organization's application, which sends the person back to Web Mail; any other by IMAP and SMTP with a password made
 * for applications, which goes to the server once and is never shown again, or by signing in at the servers' sign-in
 * service where the organization set one; a mailbox Microsoft 365 shares with the person, through their own, picked from
 * those Microsoft says they may open or typed; and a mailbox delegated to them in Gmail, by its address. A provider the
 * organization does not offer is shown disabled with why (COM-08).
 */

interface Server {
  host: string;
  port: string;
  security: MailSecurity;
}

function serverFieldsFor(server: MailServerAddress): Server {
  return { ...server, port: String(server.port) };
}

export function AddMailbox({
  email,
  options,
  mailboxes,
  reconnect,
  onClose,
  onAdded,
}: {
  email?: string;
  options: MailConnectOption[];
  mailboxes: Mailbox[];
  reconnect?: Mailbox;
  onClose: () => void;
  onAdded: (address: string) => void;
}) {
  const t = useT();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  const option = (provider: MailConnectOption["provider"]) => options.find((entry) => entry.provider === provider);
  const oauth = Boolean(option("imap")?.oauth);
  const services = options.flatMap((item) =>
    item.available ? (item.services ?? []).map((service) => ({ ...service, provider: item.provider })) : [],
  );
  const match = services.find((item) => item.domain === (reconnect?.address ?? email)?.split("@").pop()?.toLowerCase());
  const [selected, setSelected] = useState(
    match ?? (services.length === 1 && !mailboxes.length ? services[0] : undefined),
  );
  const preset = selected?.preset
    ? { ...selected.preset, displayName: selected.name }
    : option("imap")?.available
      ? option("imap")?.preset
      : undefined;
  const suggestion = workMailProvider(preset);
  const name = preset?.displayName || t(suggestion?.labelKey ?? "mail.setup.work");
  // Only skip the picker for a first mailbox with a single recommended route. Back still offers manual setup.
  const onlySuggestion = services.length <= 1 && !options.some((entry) => entry.available && entry.provider !== "imap");
  const initial = reconnect
    ? reconnect.provider === "imap" && match
      ? preset
      : undefined
    : !mailboxes.length && onlySuggestion
      ? preset
      : undefined;
  const [guided, setGuided] = useState(Boolean(initial));
  const [kind, setKind] = useState<"choose" | "imap" | "shared" | "delegated">(
    initial || reconnect?.provider === "imap" ? "imap" : "choose",
  );
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  const [form, setForm] = useState({
    address: reconnect?.address ?? (initial && (!selected || match) ? (email ?? "") : ""),
    name: "",
    user: "",
    password: "",
  });
  const [imap, setImap] = useState<Server>(
    initial ? serverFieldsFor(initial.imap) : { host: "", port: "993", security: "tls" },
  );
  const [smtp, setSmtp] = useState<Server>(
    initial ? serverFieldsFor(initial.smtp) : { host: "", port: "465", security: "tls" },
  );
  const microsoft = mailboxes.filter(
    (mailbox) =>
      mailbox.provider === "microsoft" &&
      mailbox.kind === "personal" &&
      mailbox.rights.read &&
      mailbox.state !== "reconnect",
  );
  const gmail = mailboxes.filter(
    (mailbox) =>
      mailbox.provider === "gmail" &&
      mailbox.kind === "personal" &&
      mailbox.rights.read &&
      mailbox.state !== "reconnect",
  );
  const [via, setVia] = useState(microsoft[0]?.address ?? "");
  const [shared, setShared] = useState("");
  const [method, setMethod] = useState<"password" | "oauth">(initial && oauth ? "oauth" : "password");
  function chooseOrganizationServers(service?: (typeof services)[number]) {
    const pair = service?.preset ?? option("imap")?.preset;
    if (!pair) return;
    setSelected(service);
    setGuided(true);
    setKind("imap");
    setMethod(oauth ? "oauth" : "password");
    setForm({ address: !service || service === match ? (email ?? "") : "", name: "", user: "", password: "" });
    setImap(serverFieldsFor(pair.imap));
    setSmtp(serverFieldsFor(pair.smtp));
  }
  function back() {
    setProblem("");
    setForm({ ...form, password: "" });
    if (guided) {
      setGuided(false);
      setMethod("password");
      setImap({ host: "", port: "993", security: "tls" });
      setSmtp({ host: "", port: "465", security: "tls" });
    }
    setKind("choose");
  }
  // The shared mailboxes Microsoft 365 lets the person open, asked for through the mailbox chosen.
  const [found, setFound] = useState<MailSharedCandidate[] | undefined>();
  useEffect(
    () =>
      scheduleLoad(() => {
        if (kind !== "shared" || !via) return;
        let current = true;
        setFound(undefined);
        mailApi
          .findShared(via)
          .then((answer) => {
            if (current) setFound(answer.mailboxes);
          })
          .catch((failure) => {
            if (current) {
              setFound([]);
              setProblem(errorText(failure));
            }
          });
        return () => {
          current = false;
        };
      }),
    [kind, via],
  );

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setProblem("");
    try {
      await work();
    } catch (failure) {
      setProblem(errorText(failure));
    } finally {
      setBusy(false);
    }
  };
  const signIn = (provider: "gmail" | "microsoft") =>
    run(async () => {
      const { authorizationUrl } = await mailApi.connect(
        provider,
        reconnect?.provider === provider ? reconnect.address : undefined,
      );
      location.assign(authorizationUrl);
    });
  const portsValid = validPort(imap.port) && validPort(smtp.port);
  const servers = () => ({
    imap: { host: imap.host.trim(), port: Number(imap.port), security: imap.security },
    smtp: { host: smtp.host.trim(), port: Number(smtp.port), security: smtp.security },
  });
  const addImap = (event: FormEvent) => {
    event.preventDefault();
    if (!portsValid || busy) return;
    if (method === "oauth") {
      void run(async () => {
        const { authorizationUrl } = await mailApi.connectImap({
          address: form.address.trim(),
          ...(form.name.trim() ? { name: form.name.trim() } : {}),
          ...(form.user.trim() ? { user: form.user.trim() } : {}),
          ...servers(),
        });
        location.assign(authorizationUrl);
      });
      return;
    }
    void run(async () => {
      const { account } = await mailApi.addImap({
        address: form.address.trim(),
        ...(form.name.trim() ? { name: form.name.trim() } : {}),
        ...(form.user.trim() ? { user: form.user.trim() } : {}),
        password: form.password,
        imap: { host: imap.host.trim(), port: Number(imap.port), security: imap.security },
        smtp: { host: smtp.host.trim(), port: Number(smtp.port), security: smtp.security },
      });
      // The password is not kept in the page once the server has it.
      setForm({ ...form, password: "" });
      onAdded(account.address);
    });
  };
  const addShared = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      onAdded((await mailApi.addShared(via, shared.trim())).account.address);
    });
  };
  const openFound = (address: string) =>
    void run(async () => {
      onAdded((await mailApi.addShared(via, address)).account.address);
    });
  const choose = (next: "shared" | "delegated") => {
    setVia((next === "shared" ? microsoft : gmail)[0]?.address ?? "");
    setShared("");
    setKind(next);
  };
  const server = (label: string, value: Server, change: (value: Server) => void, ports: [string, string]) => (
    <fieldset className="ml-servers">
      <legend>{label}</legend>
      <label className="ml-option">
        <span>{t("mail.add.host")}</span>
        <input required value={value.host} onChange={(event) => change({ ...value, host: event.target.value })} />
      </label>
      <label className="ml-option">
        <span>{t("mail.add.port")}</span>
        <PortField value={value.port} onChange={(event) => change({ ...value, port: event.target.value })} />
      </label>
      <label className="ml-option">
        <span>{t("mail.add.security")}</span>
        <SelectControl
          value={value.security}
          onChange={(event) => {
            const security = event.target.value as MailSecurity;
            change({
              ...value,
              security,
              port: security === "tls" ? ports[0] : security === "starttls" ? ports[1] : value.port,
            });
          }}
        >
          <option value="tls">{t("mail.add.tls")}</option>
          <option value="starttls">{t("mail.add.starttls")}</option>
          <option value="none">{t("mail.add.none")}</option>
        </SelectControl>
      </label>
    </fieldset>
  );

  const identityFields = (
    <>
      {!reconnect && (
        <label className="ml-option">
          <span>{t("mail.add.name")}</span>
          <input value={form.name} onChange={(event) => setForm({ ...form, name: event.target.value })} />
        </label>
      )}
      <label className="ml-option">
        <span>{t("mail.add.user")}</span>
        <input
          value={form.user}
          placeholder={form.address}
          autoComplete="username"
          onChange={(event) => setForm({ ...form, user: event.target.value })}
        />
      </label>
    </>
  );
  const serverFields = (
    <>
      {server(t("mail.add.imapServer"), imap, setImap, ["993", "143"])}
      {server(t("mail.add.smtpServer"), smtp, setSmtp, ["465", "587"])}
    </>
  );
  const detectedBrand = detectMailBrand({ address: form.address, host: imap.host.trim() || smtp.host.trim() });
  const applyPreset = (preset: MailImapPreset) => {
    setImap({ ...preset.imap });
    setSmtp({ ...preset.smtp });
  };
  const onAddressChange = (nextAddress: string) => {
    setForm({ ...form, address: nextAddress });
    if (!imap.host.trim() && !smtp.host.trim()) {
      const matched = presetForAddress(nextAddress);
      if (matched) applyPreset(matched);
    }
  };

  const recommended =
    guided &&
    preset &&
    (["imap", "smtp"] as const).every((key) => {
      const value = key === "imap" ? imap : smtp;
      return (
        value.host === preset[key].host &&
        Number(value.port) === preset[key].port &&
        value.security === preset[key].security
      );
    });
  const mark = suggestion ? <MailProviderMark brand={suggestion.brand} /> : <Mail size={20} aria-hidden="true" />;
  const title = reconnect
    ? t("mail.add.reconnectTitle")
    : options.some((option) => option.available)
      ? t("mail.add.title")
      : t("mail.web.setupRequirements");
  return (
    <dialog ref={dialog} className="ml-dialog ml-add-mailbox" onCancel={onClose} aria-label={title}>
      <header>
        <h2>{title}</h2>
        <button
          type="button"
          className="ml-round"
          aria-label={t("mail.add.close")}
          title={t("mail.add.close")}
          onClick={onClose}
        >
          <X size={20} />
        </button>
      </header>
      {reconnect && <p className="ml-why">{t("mail.add.reconnectHint", { address: reconnect.address })}</p>}
      {kind === "choose" && (
        <div className="ml-providers">
          {!reconnect &&
            (match ? [match, ...services.filter((item) => item !== match)] : services).map((item) => (
              <div key={item.domain}>
                <Button
                  variant={item === match ? "tonal" : "outlined"}
                  disabled={busy}
                  className="ml-work-provider"
                  onClick={() =>
                    item.provider === "imap" ? chooseOrganizationServers(item) : void signIn(item.provider)
                  }
                >
                  <Mail size={20} />
                  <span>
                    {item.name} · {item.domain}
                  </span>
                </Button>
              </div>
            ))}
          {!reconnect && !services.length && preset && (
            <div>
              <Button
                variant="tonal"
                className="ml-work-provider"
                disabled={busy}
                onClick={() => chooseOrganizationServers()}
              >
                {mark}
                <span>{name}</span>
              </Button>
              <p className="ml-why">{t("mail.setup.workHint", { host: preset.imap.host })}</p>
            </div>
          )}
          {(["gmail", "microsoft"] as const)
            .filter((provider) => (reconnect ? reconnect.provider === provider : !option(provider)?.managedOnly))
            .map((provider) => {
              const state = option(provider);
              return (
                <div key={provider}>
                  <button
                    type="button"
                    className="ml-outlined ml-provider-btn"
                    disabled={busy || !state?.available}
                    aria-describedby={state?.available ? undefined : `ml-why-${provider}`}
                    onClick={() => void signIn(provider)}
                  >
                    <MailProviderMark brand={provider} size={20} />
                    <span>{t(`mail.add.${provider}`)}</span>
                  </button>
                  {!state?.available && (
                    <p className="ml-why" id={`ml-why-${provider}`}>
                      {state?.reason ?? t("mail.add.notOffered")}
                    </p>
                  )}
                </div>
              );
            })}
          {!reconnect && !option("imap")?.managedOnly && (
            <div>
              <button
                type="button"
                className="ml-outlined ml-provider-btn"
                disabled={!option("imap")?.available}
                aria-describedby={option("imap")?.available ? undefined : "ml-why-imap"}
                onClick={() => setKind("imap")}
              >
                <Mail size={20} aria-hidden="true" />
                <span>{t("mail.add.imap")}</span>
              </button>
              {option("imap")?.available ? (
                <div className="ml-provider-preview-strip" aria-hidden="true">
                  {IMAP_PREVIEW_BRANDS.map((brand) => (
                    <MailProviderMark key={brand} brand={brand} size={16} />
                  ))}
                </div>
              ) : (
                <p className="ml-why" id="ml-why-imap">
                  {option("imap")?.reason ?? t("mail.add.notOffered")}
                </p>
              )}
            </div>
          )}
          {!reconnect && microsoft.length > 0 && (
            <div>
              <button type="button" className="ml-outlined ml-provider-btn" onClick={() => choose("shared")}>
                <MailProviderMark brand="microsoft" size={18} />
                <span>{t("mail.add.shared")}</span>
              </button>
            </div>
          )}
          {!reconnect && gmail.length > 0 && (
            <div>
              <button type="button" className="ml-outlined ml-provider-btn" onClick={() => choose("delegated")}>
                <MailProviderMark brand="gmail" size={18} />
                <span>{t("mail.add.delegated")}</span>
              </button>
            </div>
          )}
        </div>
      )}
      {kind === "imap" && (
        <form className="ml-add-form" onSubmit={addImap} aria-label={t("mail.add.imap")}>
          {guided && (
            <div className="ml-detected-provider">
              {recommended ? mark : <Mail size={20} aria-hidden="true" />}
              <span>{recommended ? name : t("mail.setup.imapSettings")}</span>
            </div>
          )}
          {guided && <p className="ml-why">{t(method === "oauth" ? "mail.setup.login" : "mail.setup.code")}</p>}
          {!reconnect && !guided && (
            <fieldset className="ml-imap-presets ow-group" aria-label={t("mail.add.presets")}>
              <span className="ml-imap-presets-label">{t("mail.add.presets")}</span>
              <div className="ml-imap-presets-list">
                {IMAP_PROVIDER_PRESETS.map((preset) => {
                  const active = imap.host.trim().toLowerCase() === preset.imap.host;
                  return (
                    <Button
                      key={preset.brand}
                      size="sm"
                      variant="outlined"
                      active={active}
                      className={`ml-imap-preset${active ? " active" : ""}`}
                      onClick={() => applyPreset(preset)}
                    >
                      <MailProviderMark brand={preset.brand} size={16} />
                      <span>{t(preset.labelKey)}</span>
                    </Button>
                  );
                })}
              </div>
            </fieldset>
          )}
          {!guided && detectedBrand && (
            <output className="ml-detected-provider">
              <MailProviderMark brand={detectedBrand} size={20} />
              <span>{t("mail.add.detectedProvider", { provider: t(mailBrandLabelKey(detectedBrand)) })}</span>
            </output>
          )}
          <label className="ml-option">
            <span>{t("mail.add.address")}</span>
            <input
              type="email"
              required
              readOnly={Boolean(reconnect)}
              value={form.address}
              onChange={(event) => onAddressChange(event.target.value)}
            />
          </label>
          {!guided && identityFields}
          {oauth && (
            <fieldset className="ml-servers">
              <legend>{t("mail.add.method")}</legend>
              <label className="ml-choice">
                <input
                  type="radio"
                  name="ml-method"
                  checked={method === "password"}
                  onChange={() => setMethod("password")}
                />{" "}
                {t("mail.add.methodPassword")}
              </label>
              <label className="ml-choice">
                <input type="radio" name="ml-method" checked={method === "oauth"} onChange={() => setMethod("oauth")} />{" "}
                {t("mail.add.methodOAuth")}
              </label>
            </fieldset>
          )}
          {method === "password" ? (
            <>
              <label className="ml-option">
                <span>{t(guided ? "mail.setup.appPassword" : "mail.add.password")}</span>
                <input
                  type="password"
                  required
                  autoComplete="new-password"
                  value={form.password}
                  onChange={(event) => setForm({ ...form, password: event.target.value })}
                />
              </label>
              {!guided && <p className="ml-why">{t("mail.add.passwordHint")}</p>}
            </>
          ) : (
            !guided && <p className="ml-why">{t("mail.add.oauthHint")}</p>
          )}
          {guided ? (
            <details
              onInvalidCapture={(event) => {
                event.currentTarget.open = true;
              }}
            >
              <summary>
                {t("mail.setup.advanced")}
                {!(recommended && suggestion) && (
                  <span className="ml-server-summary">
                    {" "}
                    ·{" "}
                    <bdi>
                      {imap.host} / {smtp.host}
                    </bdi>
                  </span>
                )}
              </summary>
              {identityFields}
              {serverFields}
            </details>
          ) : (
            serverFields
          )}
          <div className="ml-option-actions">
            {!reconnect && (
              <button type="button" className="ml-text-button" disabled={busy} onClick={back}>
                {t("mail.add.back")}
              </button>
            )}
            <button type="submit" className="ml-filled" disabled={busy || !portsValid}>
              {t(
                busy
                  ? "mail.add.checking"
                  : method === "oauth"
                    ? "mail.add.signIn"
                    : reconnect
                      ? "mail.add.reconnect"
                      : "mail.add.add",
              )}
            </button>
          </div>
        </form>
      )}
      {(kind === "shared" || kind === "delegated") && (
        <form
          className="ml-add-form"
          onSubmit={addShared}
          aria-label={t(kind === "shared" ? "mail.add.shared" : "mail.add.delegated")}
        >
          <p className="ml-why">{t(kind === "shared" ? "mail.add.sharedHint" : "mail.add.delegatedHint")}</p>
          <label className="ml-option">
            <span>{t("mail.add.through")}</span>
            <SelectControl value={via} onChange={(event) => setVia(event.target.value)}>
              {(kind === "shared" ? microsoft : gmail).map((mailbox) => (
                <option key={mailbox.address} value={mailbox.address}>
                  {mailbox.address}
                </option>
              ))}
            </SelectControl>
          </label>
          {kind === "shared" &&
            (found === undefined ? (
              <LoadingBar label={t("mail.add.finding")} />
            ) : found.length ? (
              <ul className="ml-found" aria-label={t("mail.add.found")}>
                {found.map((entry) => (
                  <li key={entry.address}>
                    <span>
                      <b>{entry.name ?? entry.address}</b>
                      {entry.name && (
                        <>
                          {" "}
                          <span className="ml-why">{entry.address}</span>
                        </>
                      )}
                    </span>
                    {entry.opened ? (
                      <span className="ml-why">{t("mail.add.opened")}</span>
                    ) : (
                      <button
                        type="button"
                        className="ml-text-button"
                        disabled={busy}
                        aria-label={`${t("mail.add.open")} ${entry.address}`}
                        onClick={() => openFound(entry.address)}
                      >
                        {t("mail.add.open")}
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="ml-why">{t("mail.add.foundNone")}</p>
            ))}
          <label className="ml-option">
            <span>{t(kind === "shared" ? "mail.add.sharedAddress" : "mail.add.delegatedAddress")}</span>
            <input type="email" required value={shared} onChange={(event) => setShared(event.target.value)} />
          </label>
          <div className="ml-option-actions">
            <button type="button" className="ml-text-button" onClick={() => setKind("choose")}>
              {t("mail.add.back")}
            </button>
            <button type="submit" className="ml-filled" disabled={busy}>
              {t("mail.add.open")}
            </button>
          </div>
        </form>
      )}
      {problem && (
        <p className="ml-problem" role="alert">
          {problem}
        </p>
      )}
    </dialog>
  );
}
