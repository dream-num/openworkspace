import type * as ParserModule from "@babel/parser";
import type { FUniver } from "@univerjs/core/facade";
import { readPresentation, SlideError } from "./slides.ts";
import type { Presentation } from "./slides.ts";

type Statement = ReturnType<typeof ParserModule.parse>["program"]["body"][number];
type Expression = Extract<Statement, { type: "ExpressionStatement" }>["expression"];
type Slide = ReturnType<Presentation["appendSlide"]>;

const methods = new Set([
  "insertShape",
  "setSize",
  "setAbsolutePosition",
  "setRotation",
  "setCustomGeometry",
  "setTransform",
  "setStartPoint",
  "setEndPoint",
  "setSolidFill",
  "setGradientFill",
  "setNoneFill",
  "setFillOpacity",
  "setStrokeOpacity",
  "setStrokeColor",
  "setStrokeWidth",
  "setStrokeLineType",
  "setStrokeLineCapType",
  "setStrokeLineDashType",
  "setStrokeLineJoinType",
  "getText",
  "newRichText",
  "paragraph",
  "span",
  "align",
  "setRichText",
  "setText",
  "setTextStyle",
  "setTextBoxOptions",
]);

function unsupported(): never {
  throw new SlideError("Unsupported SVG compiler output. Simplify the affected SVG element and retry the same page.");
}

// The CLI emits JavaScript. Consume only its declarative subset. There is no
// script runtime, global scope, dynamic property access, file or network API.
function draw(api: FUniver, slide: Slide, statements: Statement[]) {
  const shapes = new Map<string, unknown>();
  function value(node: Expression, depth = 0): unknown {
    if (depth > 128) unsupported();
    const child = (part: Expression) => value(part, depth + 1);
    switch (node.type) {
      case "NumericLiteral":
        return Number.isFinite(node.value) ? node.value : unsupported();
      case "BooleanLiteral":
      case "StringLiteral":
        return node.value;
      case "NullLiteral":
        return null;
      case "UnaryExpression":
        if (node.operator !== "-" || node.argument.type !== "NumericLiteral") unsupported();
        return -node.argument.value;
      case "Identifier":
        if (node.name === "slide") return slide;
        if (node.name === "univerAPI") return api;
        if (shapes.has(node.name)) return shapes.get(node.name);
        return unsupported();
      case "ArrayExpression":
        return node.elements.map((item) => (!item || item.type === "SpreadElement" ? unsupported() : child(item)));
      case "ObjectExpression":
        return Object.fromEntries(
          node.properties.map((prop) => {
            if (prop.type !== "ObjectProperty" || prop.computed || prop.shorthand) unsupported();
            const key =
              prop.key.type === "Identifier"
                ? prop.key.name
                : prop.key.type === "StringLiteral"
                  ? prop.key.value
                  : unsupported();
            if (["__proto__", "prototype", "constructor"].includes(key)) unsupported();
            // Object properties can also be binding patterns in a destructuring
            // declaration. This visitor is reached only from an expression.
            return [key, child(prop.value as Expression)];
          }),
        );
      case "MemberExpression": {
        const keys: string[] = [];
        let base: Expression = node;
        while (base.type === "MemberExpression") {
          if (base.computed || base.property.type !== "Identifier" || base.object.type === "Super") unsupported();
          keys.unshift(base.property.name);
          base = base.object;
        }
        if (base.type !== "Identifier" || base.name !== "univerAPI" || keys.length !== 3 || keys[0] !== "Enum")
          unsupported();
        const group = (api.Enum as unknown as Record<string, Record<string, unknown>>)[keys[1]];
        if (!group || !Object.hasOwn(group, keys[2])) unsupported();
        const result = group[keys[2]];
        return typeof result === "number" || typeof result === "string" ? result : unsupported();
      }
      case "CallExpression": {
        const member = node.callee;
        if (member.type !== "MemberExpression" || member.computed || member.property.type !== "Identifier")
          unsupported();
        const name = member.property.name;
        if (!methods.has(name) || (member.object.type !== "Identifier" && member.object.type !== "CallExpression"))
          unsupported();
        const receiver = child(member.object) as Record<string, unknown>;
        const method = receiver?.[name];
        if (typeof method !== "function") unsupported();
        const args = node.arguments.map((arg) =>
          arg.type === "SpreadElement" || arg.type === "ArgumentPlaceholder" ? unsupported() : child(arg),
        );
        return Reflect.apply(method, receiver, args);
      }
      default:
        return unsupported();
    }
  }

  for (const statement of statements) {
    if (statement.type === "VariableDeclaration" && statement.kind === "const" && statement.declarations.length === 1) {
      const { id, init } = statement.declarations[0];
      if (
        id.type !== "Identifier" ||
        !/^_e\d+$/.test(id.name) ||
        shapes.has(id.name) ||
        init?.type !== "CallExpression"
      )
        unsupported();
      const shape = value(init);
      if (!shape) throw new SlideError("Unable to insert an editable SVG shape.");
      shapes.set(id.name, shape);
    } else if (statement.type === "ExpressionStatement" && statement.expression.type === "CallExpression") {
      value(statement.expression);
    } else if (
      statement.type === "IfStatement" &&
      !statement.alternate &&
      statement.consequent.type === "ThrowStatement"
    ) {
      // Compiler guards test successful insertion and connector support.
      // Both are checked at the point of use above. Never evaluate a guard.
      continue;
    } else unsupported();
  }
  if (!shapes.size) throw new SlideError("The SVG contains no editable elements.");
}

export interface SvgPage {
  page: number;
  svg: string;
  notes?: string;
}

export async function compileSlide(api: FUniver, deck: Presentation, { page, svg, notes }: SvgPage) {
  const pages = deck.getSlides();
  if (!Number.isSafeInteger(page) || page < 1 || page > pages.length + 1)
    throw new SlideError("Replace an existing page or append the next page.");
  if (typeof svg !== "string" || svg.length > 64_000 || /<!DOCTYPE|<!ENTITY|<image\b|<use\b/i.test(svg)) {
    throw new SlideError("Use a self-contained SVG up to 64,000 characters with inline shapes, paths and text.");
  }
  const { compileSvgToFacade, isSvgFacadeError } = await import("@univer-cli/svg-facade");
  const source = svg
    .trim()
    .replace(/^<!\[CDATA\[([\s\S]+)\]\]>$/, "$1")
    .replace(/^```(?:svg|xml)?\s*([\s\S]+?)\s*```$/i, "$1");
  const result = await compileSvgToFacade(source, {
    assetResolver() {
      throw new SlideError("External SVG assets are unavailable.");
    },
  }).catch((error: unknown) => {
    if (isSvgFacadeError(error)) throw new SlideError(error.message.slice(0, 800));
    throw error;
  });
  const { width, height } = deck.getPageSize();
  if (result.viewport.width !== width || result.viewport.height !== height)
    throw new SlideError(`Use the presentation size width="${width}" height="${height}".`);
  const issues = [...new Set([...result.warnings, ...result.lints])];
  if (issues.length)
    throw new SlideError(
      `Page ${page} was not changed. Correct this page and retry.\n${issues.join("\n")}`.slice(0, 900),
    );
  if (result.code.length > 512_000) throw new SlideError("Simplify this page before compiling.");
  const { parse } = await import("@babel/parser");
  const { body } = parse(result.code).program;
  if (body.length > 1800) throw new SlideError("Use fewer elements on this page.");
  const slide = pages[page - 1] ?? deck.appendSlide();
  for (const id of slide.getData().elementOrder?.slice() ?? []) {
    const element = slide.getElementById(id);
    if (!element || !slide.deleteElement(element)) throw new SlideError("Could not clear the selected page.");
  }
  draw(api, slide, body);
  if (notes !== undefined) slide.setSpeakerNotes(notes);
  return readPresentation(deck, slide.getId());
}
