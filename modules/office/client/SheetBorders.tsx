import { BorderStyleManagerService, SetBorderBasicCommand } from "@univerjs/sheets";
import type { IBorderInfo } from "@univerjs/sheets";
import { ComponentManager, connectInjector } from "@univerjs/ui";
import type { ICustomComponentProps } from "@univerjs/ui";
import type { ComponentType } from "react";
import { PickerPanel } from "./NativeMenu";
import type { SheetSession } from "./sheet";

export function sheetBorders(session: SheetSession) {
  const { injector, commands } = session;
  const component: ComponentType<ICustomComponentProps<IBorderInfo>> | undefined = injector
    .get(ComponentManager)
    .get("UI_PLUGIN_SHEETS_BORDER_PANEL_COMPONENT");
  if (!component || !commands.has(SetBorderBasicCommand.id) || !injector.has(BorderStyleManagerService)) return;
  const Panel = connectInjector(component, injector);
  return (close: () => void) => (
    <PickerPanel padded>
      <Panel
        value={injector.get(BorderStyleManagerService).getBorderInfo()}
        onChange={(value) => {
          close();
          void commands.execute(SetBorderBasicCommand.id, { value });
        }}
      />
    </PickerPanel>
  );
}
