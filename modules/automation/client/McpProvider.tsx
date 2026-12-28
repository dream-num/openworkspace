import { mcpProviders, SIGNED_IN_ROUTE } from "@open-workspace/automation-contracts/connectors";
import { useT } from "@open-workspace/client-core/i18n";
import { workspaceOrigin } from "@open-workspace/client-core/server";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { artworkIcon } from "@open-workspace/client-core/ui/symbol";
import { TextArea } from "@open-workspace/client-core/ui/TextArea";
import { useState } from "react";
import sprite from "./provider-marks.svg?no-inline";

const marks = new Map(mcpProviders.map((provider) => [provider.id, artworkIcon(sprite, "mcp-" + provider.id)]));

export function ProviderMark({ id, size = 28 }: { id?: string; size?: number }) {
  const Mark = id && marks.get(id);
  // oxlint-disable-next-line react/static-components -- The module-level artwork registry holds stable provider icon components.
  return Mark ? <Mark className="cn-provider-mark" size={size} /> : null;
}

/** An edited address or a custom server always requires explicit client details. */
export function useMcpRegistration(provider: string, address: string) {
  const t = useT();
  const [manual, setManual] = useState(false);
  const available = mcpProviders.some(
    (item) => item.name === provider && item.address === address.trim() && item.registrationOrigin,
  );
  return {
    automatic: available && !manual,
    reset: () => setManual(false),
    choice: available && (
      <label className="fl-conn-check">
        <input type="checkbox" checked={!manual} onChange={(event) => setManual(!event.target.checked)} />
        {t("flows.connectors.autoRegister")}
      </label>
    ),
  };
}

export function McpProvider({
  value,
  address,
  onSelect,
}: {
  value: string;
  address: string;
  onSelect(name: string, address: string): void;
}) {
  const t = useT();
  const selected = mcpProviders.find((item) => item.name === value && item.address === address.trim());
  return (
    <label className="fl-conn-field">
      {t("flows.connectors.provider")}
      {selected && <ProviderMark id={selected.id} size={24} />}
      <SelectControl
        value={value}
        onChange={(event) => {
          const provider = mcpProviders.find((item) => item.name === event.target.value);
          onSelect(provider?.name ?? "", provider?.address ?? "");
        }}
      >
        <option value="">{t("flows.connectors.customServer")}</option>
        {mcpProviders.map((provider) => (
          <option key={provider.name}>{provider.name}</option>
        ))}
      </SelectControl>
    </label>
  );
}

export function RedirectUri({ wrap = false }: { wrap?: boolean }) {
  const t = useT();
  const url = workspaceOrigin() + SIGNED_IN_ROUTE;
  const label = t("flows.connectors.redirectUri");
  if (wrap)
    return (
      <TextArea label={label} readOnly dir="ltr" rows={2} value={url} onFocus={(event) => event.target.select()} />
    );
  return (
    <label className="fl-conn-field">
      {label}
      <input readOnly value={url} onFocus={(event) => event.target.select()} />
    </label>
  );
}
