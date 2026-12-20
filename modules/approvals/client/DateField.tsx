import type { ComponentProps } from "react";
import { useT } from "@open-workspace/client-core/i18n";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import "./date-field.css";

/** Keep native calendar and keyboard behavior, but show the workspace hint when the field is empty. */
export function DateField(props: ComponentProps<"input">) {
  const locale = useFormatLocale();
  const t = useT();
  return (
    <span className="ap-date">
      <input {...props} type="date" lang={locale} />
      {!props.value && <span aria-hidden="true">{t("approvals.form.dateHint")}</span>}
    </span>
  );
}
