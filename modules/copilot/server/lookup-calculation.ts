/** A calculation is local to one completed read plan. The model can name
 * observations and select an operation, never provide code or its result. */
type Row = Record<string, unknown>;
const object = (value: unknown): value is Row => !!value && typeof value === "object" && !Array.isArray(value);
const exact = (row: Row, keys: string[]) => Object.keys(row).length === keys.length && keys.every(k => Object.hasOwn(row, k));

export function matrix(values: unknown[]) {
  const [header, ...rows] = values;
  if (!Array.isArray(header) || !header.length || header.length > 128 || !rows.length || rows.length > 1000 ||
      !rows.every((row): row is unknown[] => Array.isArray(row) && row.length === header.length)) return;
  return { header, rows };
}

type Table = NonNullable<ReturnType<typeof matrix>>;
export type Filter = { column: number; value: string; exclude: boolean };

export function subset(table: Table, filters: Filter[]) {
  return table.rows.filter(row => filters.every(f => (row[f.column] === f.value) !== f.exclude));
}

// Decimal quantities share one integer scale. Never round a result to make a claim pass.
function sum(values: number[]) {
  if (!values.length || values.some(n => !Number.isFinite(n) || /e/i.test(String(n)))) return;
  const scale = 10 ** Math.max(...values.map(n => String(n).split(".")[1]?.length ?? 0));
  if (!Number.isSafeInteger(scale)) return;
  let total = 0;
  for (const n of values) {
    const units = Math.round(n * scale);
    if (!Number.isSafeInteger(units) || units / scale !== n) return;
    total += units;
    if (!Number.isSafeInteger(total)) return;
  }
  return total / scale;
}

export function aggregate(table: Table, filters: Filter[], operation: string, column: number, distinct = -1) {
  let rows = subset(table, filters);
  if (distinct >= 0) {
    const groups = new Map<unknown, unknown[]>();
    for (const row of rows) {
      const key = row[distinct];
      if (!(typeof key === "string" && key.trim()) && !Number.isSafeInteger(key)) return;
      const previous = groups.get(key);
      if (previous && operation !== "count" && previous[column] !== row[column]) return;
      groups.set(key, row);
    }
    rows = [...groups.values()];
  }
  if (operation === "count") return rows.length;
  const cells = rows.map(row => row[column]);
  if (!cells.length || !cells.every((n): n is number => typeof n === "number" && Number.isFinite(n))) return;
  if (operation === "sum") return sum(cells);
  if (operation === "min") return Math.min(...cells);
  if (operation === "max") return Math.max(...cells);
}

const field = { type: "string", maxLength: 128 };
const filters = { type: "array", maxItems: 12, items: {
  type: "object", additionalProperties: false, required: ["field", "value", "exclude"],
  properties: { field, value: field, exclude: { type: "boolean" } },
} };

export function tablePlan(table: Table, required: Filter[], key?: number) {
  const { header, rows } = table;
  if (!header.every((x): x is string => typeof x === "string" && !!x.trim() && x.length <= 128) ||
      new Set(header).size !== header.length) return;
  return {
    instruction: "Choose count, sum, min or max. Give exact column names and every filter as field, value, exclude. For count leave column empty. Leave distinct empty unless the person asked to deduplicate.",
    schema: {
      operation: { type: "string", enum: ["count", "sum", "min", "max"] },
      column: { ...field, description: "Numeric column, empty for row count." },
      distinct: { ...field, description: "Deduplicate by this field only when requested, otherwise empty." },
      filters: { ...filters, description: "All requested conditions, AND together. Use exact column names and cell strings." },
    },
    evaluate(plan: Row) {
      if (!exact(plan, ["operation", "column", "distinct", "filters", "answer"]) ||
          typeof plan.operation !== "string" || typeof plan.column !== "string" || typeof plan.distinct !== "string" ||
          !Array.isArray(plan.filters) || plan.filters.length > 12) return;
      const column = header.indexOf(plan.column), distinct = header.indexOf(plan.distinct);
      if (plan.operation === "count" ? plan.column !== "" : column < 0) return;
      if (plan.distinct !== (key === undefined ? "" : header[key])) return;
      const predicates: Filter[] = [];
      for (const f of plan.filters) {
        if (!object(f) || !exact(f, ["field", "value", "exclude"]) || typeof f.field !== "string" ||
            typeof f.value !== "string" || !f.value.trim() || f.value.length > 128 || typeof f.exclude !== "boolean") return;
        const column = header.indexOf(f.field);
        if (column < 0 || predicates.some(p => p.column === column) ||
            !rows.some(row => row[column] === f.value) || rows.some(row => typeof row[column] !== "string")) return;
        predicates.push({ column, value: f.value, exclude: f.exclude });
      }
      if (predicates.length !== required.length || required.some(f => !predicates.some(p => p.column === f.column && p.value === f.value && p.exclude === f.exclude))) return;
      return aggregate(table, predicates, plan.operation, column, distinct);
    },
  };
}

// Match unit tokens only at the boundary of the value. The rest of the
// sentence can refer to unrelated quantities.
export function measureUnit(left: string, right: string) {
  const prefix = left.trimEnd().match(/(?:\b(?:USD|GBP|CNY|JPY|EUR|AUD|INR|CAD|RMB)|[$¥£€])$/iu);
  const suffix = right.trimStart().match(/^(?:%|(?:USD|GBP|CNY|JPY|EUR|AUD|INR|CAD|RMB|kg|g|km|m|lb|ml|l|mg|cm|mm|ft|oz|hours?|minutes?)\b|\u4ef6|\u4eba|\u5143|\u5428|\u7c73|\u516c\u65a4)/iu);
  const unit = (prefix ?? suffix)?.[0].toLowerCase();
  if (unit === "$") return "usd";
  if (unit === "rmb" || unit === "\u5143") return "cny";
  return unit;
}

export type Measurement = { value: number; unit?: string; source: number };
export function scalarPlan(observed: Measurement[]) {
  if (observed.length < 2 || observed.length > 64 || !observed.some(x => x.source > 0)) return;
  const ids = observed.map((_, i) => "v" + (i + 1));
  const catalog = observed.map(({ source, value }, i) => ids[i] + "=" + value + " (record " + source + ")");
  return {
    instruction: "Write a single addition or subtraction expression for the requested quantity, using literal numeric inputs from the catalog. No equals sign, result, units or intermediate values. Each observation can be used once. Record 0 is the person's question. Do not cite the catalog indices in the answer. " + catalog.join(", "),
    schema: { expression: { type: "string", maxLength: 1600, description: "Observed decimal numbers separated by + or -." } },
    evaluate(plan: Row) {
      if (!exact(plan, ["expression", "answer"]) || typeof plan.answer !== "string" ||
          typeof plan.expression !== "string" || plan.expression.length > 1600) return;
      const entries: Measurement[] = [];
      const unused = observed.slice();
      const supplied: number[] = [];
      // A flat ledger has no functions, precedence rules or executable syntax.
      const expression = plan.expression.trim().replaceAll("\u2212", "-");
      const number = /-?(?:0|[1-9]\d*)(?:\.\d+)?/y;
      const operation = /\s*([+-])\s*/y;
      let position = 0;
      while (position < expression.length) {
        let sign = 1;
        if (position) {
          operation.lastIndex = position;
          const next = operation.exec(expression);
          if (!next) return;
          sign = next[1] === "-" ? -1 : 1;
          position = operation.lastIndex;
        }
        number.lastIndex = position;
        const token = number.exec(expression)?.[0];
        if (!token || String(Number(token)) !== token.replace(/(\.\d*?[1-9])0+$|\.0+$/, "$1")) return;
        position = number.lastIndex;
        // A literal is a reference only when its provenance is unambiguous.
        const value = Number(token);
        const index = unused.findIndex(term => term.value === value);
        if (index < 0) return;
        const term = unused[index];
        if (unused.some(other => other.value === value && (other.source !== term.source || other.unit !== term.unit))) return;
        unused.splice(index, 1);
        if (!term.source) supplied.push(value);
        entries.push({ ...term, value: sign * value });
      }
      if (entries.length < 2 || !entries.some(e => e.source !== 0)) return;
      const [left, right] = plan.answer.replaceAll("*", "").split("[[result]]");
      const unit = measureUnit(left, right);
      const units = new Set(entries.map(e => e.unit).filter(Boolean));
      if (units.size > 1 || unit && !units.has(unit)) return;
      const result = sum(entries.map(x => x.value));
      if (result === undefined) return;
      return { result, supplied };
    },
  };
}

/** The independent correction sees the reads, never the draft or its proposed
 * result. For free text, require agreement with the original numerical claim. */
export function calculationReview(plan: ReturnType<typeof tablePlan> | ReturnType<typeof scalarPlan>, expected?: number[]) {
  if (!plan) return;
  const properties = { ...plan.schema, answer: { type: "string",
    description: "Answer in the user's language. Use [[result]] exactly once for the computed value. Include requested explanations using only quoted inputs." } };
  return {
    instruction: plan.instruction + " Write a complete answer in the original language including any requested inputs, working and sources. The server computes the value. In answer use exactly the literal [[result]] once instead of the number, and omit intermediate results. If unsupported, leave answer empty.",
    schema: { type: "object", additionalProperties: false, properties, required: Object.keys(properties) },
    resolve(data: unknown) {
      if (!object(data) || typeof data.answer !== "string" || data.answer.length > 4000 ||
          data.answer.split("[[result]]").length !== 2 ||
          /(?:\w|[.+%\u2212-]\s*)\[\[result\]\]|\[\[result\]\](?:[\w%]|\.\d|,\d|\s*[\u4e07\u4ebf])/u.test(data.answer.replaceAll("*", ""))) return;
      const value = plan.evaluate(data);
      const { result, supplied } = typeof value === "number" ? { result: value, supplied: [] } : value ?? {};
      if (result === undefined || !Number.isFinite(result) || expected && !expected.includes(result)) return;
      const column = typeof data.column === "string" && data.operation !== "count" ? data.column : undefined;
      return { text: data.answer.replace("[[result]]", String(result)).trim(), result, column, supplied };
    },
  };
}
