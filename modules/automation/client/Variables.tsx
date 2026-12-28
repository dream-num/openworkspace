import type { FlowDocument, FlowFunction, FlowStarter } from "@open-workspace/automation-contracts";
import { writePath } from "@open-workspace/automation-contracts/expression";
import type { Reference } from "@open-workspace/automation-contracts/expression";
import { variablesAt } from "@open-workspace/automation-contracts/tree";
import type { Slot, Variable } from "@open-workspace/automation-contracts/tree";
import { useT } from "@open-workspace/client-core/i18n";
import { Popover } from "@open-workspace/client-core/shell";
import { Plus, X } from "@open-workspace/client-core/ui/icons";
import { useState } from "react";
import { chipLabel, stepName } from "./Chart";
import type { InputSchema as Schema } from "./labels";

/** Both the picker and a step's fields must see exactly the same outputs at an insertion point. */
export function variablesForSlot(
  definition: FlowDocument,
  slot: Slot,
  functions: Map<string, FlowFunction>,
  starters: FlowStarter[],
  t: ReturnType<typeof useT>,
) {
  const type = definition.schedule?.on?.one?.with?.type;
  const eventData = starters.find((starter) => starter.type === type)?.data as Schema | undefined;
  return variablesAt(
    definition,
    slot,
    (name) => {
      const fn = functions.get(name);
      return fn && { name, input: fn.input as Schema, output: fn.output as Schema, title: stepName(name, t) };
    },
    eventData,
  );
}

export const typesOf = (schema: Schema | undefined): string[] =>
  [schema?.type].flat().filter((type): type is string => typeof type === "string");
const fits = (variable: Variable, schema: Schema | undefined) => {
  const wanted = typesOf(schema);
  const given = typesOf(variable.schema);
  if (!wanted.length || !given.length || wanted.includes("string")) return true;
  return given.some((type) => wanted.includes(type) || (type === "integer" && wanted.includes("number")));
};

/** Filters the variables already checked for type and scope, keeping outputs from each source together. */
function VariableChoices({ variables, onPick }: { variables: Variable[]; onPick(reference: Reference): void }) {
  const t = useT();
  const [query, setQuery] = useState("");
  const match = query.trim().toLocaleLowerCase();
  const groups = new Map<string, { name: string; options: Variable[] }>();
  const labelOf = ({ reference, schema }: Variable) => {
    const label = chipLabel(reference, t);
    const title = schema?.title;
    return reference.variable === "workflow" && typeof title === "string" && title && title !== reference.path.at(-1)
      ? `${title} · ${label}`
      : label;
  };
  for (const variable of variables) {
    const reference = variable.reference;
    const label = labelOf(variable);
    if (match && ![label, variable.label].some((text) => text.toLocaleLowerCase().includes(match))) continue;
    const name =
      reference.variable === "workflow"
        ? t("flows.chip.starter")
        : reference.variable === "context"
          ? String(reference.path[0])
          : reference.variable;
    const source =
      reference.variable === "context"
        ? writePath({ ...reference, path: reference.path.slice(0, 1) })
        : reference.variable;
    const group = groups.get(source);
    if (group) group.options.push(variable);
    else groups.set(source, { name, options: [variable] });
  }
  function output(variable: Variable) {
    return (
      <button type="button" key={writePath(variable.reference)} onClick={() => onPick(variable.reference)}>
        {labelOf(variable)}
      </button>
    );
  }
  return (
    <div className="fl-variable-choices">
      <input
        type="search"
        aria-label={t("flows.panel.searchVariables")}
        placeholder={t("flows.panel.searchVariables")}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      <p>{t("flows.panel.availableOutputs")}</p>
      {groups.size === 0 && (
        <p>
          <output>{t("flows.panel.noMatchingVariables")}</output>
        </p>
      )}
      {[...groups].map(([source, { name, options }]) =>
        match ? (
          <div key={source}>{options.map(output)}</div>
        ) : (
          <details key={source} open={groups.size === 1 && options.length <= 6}>
            <summary>{name}</summary>
            {options.map(output)}
          </details>
        ),
      )}
    </div>
  );
}

export function VariablePicker({
  variables,
  schema,
  onPick,
  optional,
}: {
  optional?: boolean;
  variables: Variable[];
  schema?: Schema;
  onPick(reference: Reference): void;
}) {
  const t = useT();
  const offered = variables.filter((variable) => fits(variable, schema));
  if (!offered.length)
    return optional ? null : (
      <button type="button" className="fl-variable-trigger" disabled>
        {t("flows.panel.noVariables")}
      </button>
    );
  return (
    <Popover
      label={t("flows.panel.insertVariable")}
      className="fl-variable-menu"
      align="start"
      icon={
        <>
          <Plus size={16} />
          {t("flows.panel.insertVariable")}
        </>
      }
    >
      <VariableChoices variables={offered} onPick={onPick} />
    </Popover>
  );
}

export function Chip({ reference, title, onRemove }: { reference: Reference; title?: string; onRemove?(): void }) {
  const t = useT();
  const source = chipLabel(reference, t);
  const name = reference.variable === "workflow" && title ? title : source;
  return (
    <span className="fl-chip" title={source}>
      {name}
      {onRemove && (
        <button type="button" aria-label={t("flows.panel.removeVariable", { name })} onClick={onRemove}>
          <X size={14} />
        </button>
      )}
    </span>
  );
}
