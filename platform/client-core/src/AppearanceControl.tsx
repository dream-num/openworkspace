import type { InterfaceThemeMode } from "@open-workspace/core/interface";
import { useSession } from "./account";
import { persistLocalAppearance } from "./boot";
import { callCapability } from "./capabilities";
import { translateText, useT } from "./i18n";
import { currentPack, packDescriptor, useAppearance } from "./interface";
import { Popover } from "./shell";
import { Lock, Monitor, Moon, Palette, Sun } from "./ui/icons";

const themeModes: readonly InterfaceThemeMode[] = ["system", "light", "dark"];

/**
 * Personal theme (`system | light | dark`) and unlocked pack palette controls (U8-6; AC8, AC17).
 * Updates DOM attributes and broadcasts across sibling tabs in `< 1 ms` with zero React tree remounts,
 * and persists to the server when signed in.
 */
export function AppearanceSection({ compact = false, themeOnly = false }: { compact?: boolean; themeOnly?: boolean }) {
  const t = useT();
  const who = useSession();
  const orgId = who?.principal?.workspace?.id;
  const signedIn = Boolean(who?.principal?.workspace);
  const appearance = useAppearance();
  const pack = currentPack();
  const desc = packDescriptor(pack?.id);
  const palettes = pack?.palettes ?? desc?.palettes ?? [];

  const chooseTheme = (mode: InterfaceThemeMode) => {
    persistLocalAppearance({ theme: mode, orgId });
    if (signedIn) {
      void callCapability("admin.appearance.update", { theme: mode }).catch(() => {});
    }
  };

  const choosePalette = (paletteId: string) => {
    if (appearance.paletteLocked) return;
    persistLocalAppearance({ palette: paletteId, orgId });
    if (signedIn) {
      void callCapability("admin.appearance.update", { palette: paletteId }).catch(() => {});
    }
  };

  const body = (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events -- The group stops clicks on nested settings from dismissing the account menu.
    <fieldset
      className="ow-group account-card"
      aria-label={t("workspace.appearance.title")}
      onClick={(event) => event.stopPropagation()}
    >
      <div className={themeOnly ? "account-theme-switch" : "account-appearance-row"}>
        {!themeOnly && <span className="account-row-label">{t("workspace.appearance.theme")}</span>}
        <fieldset className="ow-group account-appearance-theme" aria-label={t("workspace.appearance.theme")}>
          {themeModes.map((mode) => (
            <button
              key={mode}
              type="button"
              data-testid={`appearance-theme-${mode}`}
              aria-pressed={appearance.theme === mode}
              className={appearance.theme === mode ? "active" : ""}
              onClick={() => chooseTheme(mode)}
            >
              {mode === "system" ? <Monitor size={16} /> : mode === "dark" ? <Moon size={16} /> : <Sun size={16} />}
              <span>{t(`workspace.appearance.theme.${mode}`)}</span>
            </button>
          ))}
        </fieldset>
      </div>

      {!themeOnly && palettes.length > 1 && (
        <div className="account-appearance-palettes">
          <div className="account-appearance-row">
            <span className="account-row-label">{t("workspace.appearance.palette")}</span>
            {appearance.paletteLocked && (
              <span className="account-appearance-locked" title={t("workspace.appearance.paletteLockedHint")}>
                <Lock size={14} />
                {t("workspace.appearance.paletteLocked")}
              </span>
            )}
          </div>
          <div className="account-appearance-swatches" role="radiogroup" aria-label={t("workspace.appearance.palette")}>
            {palettes.map((entry) => {
              const selected = appearance.palette === entry.id;
              const label = translateText(
                `workspace.appearance.palette.${pack?.id ?? desc?.id}.${entry.id}`,
                entry.label,
              );
              return (
                <button
                  key={entry.id}
                  type="button"
                  // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The selectable swatch contains custom artwork and a selection indicator.
                  role="radio"
                  aria-checked={selected}
                  disabled={appearance.paletteLocked}
                  data-testid={`appearance-palette-${entry.id}`}
                  className={`account-appearance-swatch ${selected ? "active" : ""}`}
                  title={label}
                  onClick={() => choosePalette(entry.id)}
                >
                  <span
                    style={{
                      background:
                        appearance.resolvedTheme === "dark" && entry.darkSwatch ? entry.darkSwatch : entry.swatch,
                    }}
                    aria-hidden
                  />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </fieldset>
  );

  if (compact) return body;
  return (
    <div className="account-section">
      <h3 className="account-section-label">{t("workspace.appearance.title")}</h3>
      {body}
    </div>
  );
}

/**
 * Compact shell `theme` place trigger (used on persistent rails such as Slack's rail foot). Uses the lazy `Popover`
 * from `./shell` so Base UI stays out of the entry script.
 */
export function ThemePopoverButton() {
  const t = useT();
  const { resolvedTheme } = useAppearance();
  return (
    <Popover
      className="ow-theme-popover"
      label={t("workspace.appearance.title")}
      icon={resolvedTheme === "dark" ? <Moon size={20} /> : <Palette size={20} />}
      align="start"
    >
      <AppearanceSection compact />
    </Popover>
  );
}
