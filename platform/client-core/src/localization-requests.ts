import { revisionPack } from "@open-workspace/core/language-packs";
import type { PackTexts } from "@open-workspace/core/language-packs";
import type { LocalizationPreferencesView } from "@open-workspace/core/localization-settings";
import { formatters } from "@open-workspace/intl/format";
import { negotiate } from "@open-workspace/intl/negotiate";
import { session } from "./account";
import { callCapability } from "./capabilities";
import { inDesktop } from "./desktop";
import {
  applyLocale,
  getLocale,
  leaveSetupCatalogs,
  loadLocale,
  setCatalogFallback,
  setOrganizationTexts,
} from "./i18n";
import { changeLanguage } from "./language-change";
import { deviceTimeZone, publishLocalization, setSignInLocales } from "./localization";
import type { serverStatus } from "./server";

let readSequence = 0;
let appliedSequence = 0;

/*
 * An organization's published texts, by organization and revision (GLB-022, GAT-08): a version once read never
 * changes, so each is fetched once; a newer revision is a new key, and the organizations of one browser never share.
 */
const packs = new Map<string, Promise<PackTexts | undefined>>();
const PACKS_KEPT = 8;

function organizationTexts(view: LocalizationPreferencesView) {
  const pack = revisionPack(view.context.catalogRevision);
  if (!pack || pack.locale !== view.context.uiLocale) return Promise.resolve(undefined);
  const key = `${view.workspace}\u0000${view.context.catalogRevision}`;
  let texts = packs.get(key);
  if (!texts) {
    texts = callCapability<PackTexts>("localization.catalog.texts", pack).catch(() => {
      // Without its texts the page shows the release's, and asks again next time.
      packs.delete(key);
      return undefined;
    });
    packs.set(key, texts);
    if (packs.size > PACKS_KEPT) packs.delete(packs.keys().next().value!);
  }
  return texts;
}

/**
 * In the desktop client a language that nobody chose is the client's own, which follows the system. The page starts
 * with it (apps/desktop/web/src/page.js) and keeps it, so that an editor speaks as the menus around it do. What the
 * person or their organization chose goes before it, as in the client.
 */
function asClient(view: LocalizationPreferencesView): LocalizationPreferencesView {
  const nobodyChose = ({ own, source, locked }: { own?: unknown; source: string; locked?: unknown }) =>
    own === undefined && source === "default" && !locked;
  const locale = getLocale();
  if (!inDesktop() || !nobodyChose(view.preferences.uiLocale) || !view.allowedUiLocales.includes(locale)) return view;
  const context = { ...view.context, uiLocale: locale };
  if (nobodyChose(view.preferences.formatLocale)) {
    const { hourCycle } = new Intl.DateTimeFormat(locale, { hour: "numeric", timeZone: "UTC" }).resolvedOptions();
    Object.assign(context, { formatLocale: locale, hourCycle: hourCycle ?? context.hourCycle });
  }
  return { ...view, context };
}

/**
 * Shows the resolved language with its texts. The language's catalogs and the organization's pack arrive together,
 * and only the latest view asked for is shown: an older answer arriving late never replaces a newer language or
 * pack (GAT-11). Nothing is drawn again from the start, so what a person is typing stays as it is.
 */
export async function apply(resolved: LocalizationPreferencesView) {
  const view = asClient(resolved);
  const request = ++appliedSequence;
  const loading = organizationTexts(view);
  await loadLocale(view.context.uiLocale, { organizationPack: loading }).catch(() => {});
  const pack = await loading;
  if (request !== appliedSequence) return;
  setOrganizationTexts(
    pack && {
      locale: view.context.uiLocale,
      revision: view.context.catalogRevision,
      entries: new Map(Object.entries(pack.entries)),
    },
  );
  publishLocalization(view, formatters(view.context));
}

export async function refresh(options?: { languageChange?: boolean }) {
  const request = ++readSequence;
  const applied = appliedSequence;
  const expectedWorkspace = (await session())?.principal?.workspace?.id;
  const view = asClient(
    await callCapability<LocalizationPreferencesView>("localization.preferences.get", {
      deviceTimeZone: deviceTimeZone(),
      expectedWorkspace,
    }),
  );
  const latest = () => request === readSequence && applied === appliedSequence;
  if (!latest()) return view;
  // An organization setting can change the effective language for the person who saved it.
  // Retrying the download must never repeat the administrator's write.
  if (options?.languageChange && view.context.uiLocale !== getLocale()) {
    await changeLanguage(view.context.uiLocale, async () => {
      if (latest()) await apply(view);
    });
  } else {
    await apply(view);
  }
  return view;
}

export async function saveLanguage(locale: string, expectedVersion: number, expectedWorkspace: string) {
  await callCapability<LocalizationPreferencesView>("localization.preferences.update", {
    deviceTimeZone: deviceTimeZone(),
    expectedWorkspace,
    changes: { uiLocale: { value: locale, expectedVersion } },
  }).then(apply, async (error) => {
    await refresh().catch(() => undefined);
    throw error;
  });
}

export async function load(who: Awaited<ReturnType<typeof session>>, server: Awaited<ReturnType<typeof serverStatus>>) {
  const choices = server?.modules.localization;
  if (choices) {
    setSignInLocales(choices.allowedUiLocales);
    setCatalogFallback(choices.fallback);
  }
  if (!who) return;
  if (who.principal?.workspace) {
    leaveSetupCatalogs();
    // A minimal installation may have no localization service. Its signed-in
    // pages still need the full catalogs after the initial setup steps.
    if (!choices) await loadLocale();
    else await refresh();
    return;
  }
  if (!choices) return;
  const { allowedUiLocales, fallback } = choices;
  const asked = [getLocale(), ...navigator.languages];
  await applyLocale(
    negotiate(asked, allowedUiLocales, allowedUiLocales.includes(fallback) ? fallback : allowedUiLocales[0]).locale,
  );
}
