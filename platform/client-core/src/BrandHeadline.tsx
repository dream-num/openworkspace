import { Fragment } from "react";
import { useT } from "./i18n";

/** The product's headline. It goes on in the next line between two of its clauses, never within one. */
export function BrandHeadline({ className }: { className: string }) {
  const text = useT()("workspace.brand.headline");
  const gap = /[.,]\s/.test(text) && " ";
  return (
    <p className={className}>
      {text.split(/(?<=[.,\uff0c\u3002])\s*/).map((clause, index) => (
        <Fragment key={clause}>
          {index > 0 && gap}
          <span>{clause}</span>
        </Fragment>
      ))}
    </p>
  );
}
