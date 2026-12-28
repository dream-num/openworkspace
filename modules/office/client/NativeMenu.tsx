import type { MenuAction } from "@open-workspace/client-core/ui/menu";
import type { ToolEntry } from "@open-workspace/client-core/ui/Toolbar";
import type { Injector } from "@univerjs/core";
import { ColorPicker, ConfigContext, ConfigProvider } from "@univerjs/design";
import { ComponentManager, connectInjector, EmojiPicker, SymbolPicker } from "@univerjs/ui";
import { useContext, useEffect, useRef, useState } from "react";
import type { ComponentType, ReactNode } from "react";
import type { EditorContext, EditorSession } from "./session";

type NativeSession = EditorSession & { injector: Injector };

/** Keep Univer's nested popovers in the same menu so the shell treats a selection inside one as an inside click. */
function PanelHost({ children }: { children: ReactNode }) {
  const [host, setHost] = useState<HTMLDivElement | null>(null);
  const config = useContext(ConfigContext);
  return (
    <ConfigProvider {...config} mountContainer={host}>
      {children}
      <div ref={setHost} />
    </ConfigProvider>
  );
}

/** SDK gallery buttons are outside the menu's roving focus collection. Preserve pointer hover and let Escape return to the trigger. */
export function PickerPanel({ children, padded = false }: { children: ReactNode; padded?: boolean }) {
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const root = panel.current;
    const trigger = document.activeElement;
    const popup = root?.closest('[role="menu"]');
    if (
      !root ||
      !popup?.id ||
      !trigger?.matches(":focus-visible") ||
      trigger.getAttribute("aria-controls") !== popup.id
    )
      return;
    const frame = requestAnimationFrame(() => {
      if (document.activeElement === trigger) root.querySelector<HTMLElement>("button:enabled")?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, []);
  return (
    <PanelHost>
      <div
        role="toolbar"
        tabIndex={-1}
        ref={panel}
        className={padded ? "office-native-panel" : "office-gallery-panel"}
        onMouseDown={(event) => event.stopPropagation()}
        onKeyDown={(event) => {
          if (!(event.target instanceof HTMLButtonElement)) return;
          const next = event.key === "ArrowDown" || event.key === "ArrowRight";
          if (!next && event.key !== "ArrowUp" && event.key !== "ArrowLeft") return;
          const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("button:enabled")].filter(
            (item) => item.getClientRects().length,
          );
          const from = items.indexOf(event.target);
          if (from < 0) return;
          event.preventDefault();
          event.stopPropagation();
          items[(from + (next ? 1 : -1) + items.length) % items.length].focus();
        }}
      >
        {children}
      </div>
    </PanelHost>
  );
}

/** Some ribbon controls are public through the component registry only. Let the plugin own their selection and commands. */
export function nativePanel(session: NativeSession, name: string) {
  const control: ComponentType | undefined = session.injector.get(ComponentManager).get(name);
  if (!control) return;
  const Panel = connectInjector(control, session.injector);
  return () => (
    <PickerPanel padded>
      <Panel />
    </PickerPanel>
  );
}

/** A color command shared by the editing toolbar and the Format menu. */
export function colorEntry<S extends NativeSession>(
  session: S,
  id: string,
  tool: Extract<ToolEntry<EditorContext<S>>, { type: "color" }>,
): MenuAction<EditorContext<S>> {
  const Picker = connectInjector(ColorPicker, session.injector);
  return {
    id,
    label: tool.label,
    icon: tool.icon,
    panel: (context, close) => (
      <PickerPanel padded>
        <Picker
          value={tool.value?.(context)}
          onChange={(color: string) => {
            close();
            tool.run(context, color);
          }}
        />
      </PickerPanel>
    ),
  };
}

export function characterEntries<S extends NativeSession>(
  session: S,
  command: string,
  params: (value: string) => object,
): MenuAction<EditorContext<S>>[] {
  return [
    { id: "insert.symbol", label: "Symbol", component: SymbolPicker },
    { id: "insert.emoji", label: "Emoji", component: EmojiPicker },
  ].map(({ id, label, component }) => {
    const Picker = connectInjector(component, session.injector);
    return {
      id,
      label,
      reason: "plugin",
      panel: session.commands.has(command)
        ? ({ session: current, file }, close) => (
            <PickerPanel padded>
              <Picker
                embedded
                onChange={async (value: string) => {
                  close();
                  // Docs batches typing. A picker choice is a separate edit and must reach collaboration before a reload.
                  const inDocument = file.kind === "doc" || file.kind === "smartdoc";
                  if (inDocument) current.prepareSave?.();
                  const inserted = await current.commands.execute(command, params(value));
                  if (inDocument && inserted) current.prepareSave?.();
                }}
              />
            </PickerPanel>
          )
        : undefined,
    };
  });
}
