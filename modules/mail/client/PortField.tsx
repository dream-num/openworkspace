import { inIntegerRange, IntegerField } from "@open-workspace/client-core/ui/TextField";
import type { ComponentProps } from "react";

const maxPort = 65535;

export function validPort(value: number | string) {
  return inIntegerRange(value, 1, maxPort);
}

export function PortField(props: Omit<ComponentProps<typeof IntegerField>, "min" | "max" | "required">) {
  return <IntegerField {...props} min={1} max={maxPort} required />;
}
