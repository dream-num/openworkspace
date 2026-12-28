import dagre from "@dagrejs/dagre";
import {
  createBoardStickyElement,
  getBoardsEmptySnapshot,
  planBoardGraphLayout,
  toBoardBridgeElementTransform,
} from "@univerjs-pro/boards";
import type { IBoardData } from "@univerjs-pro/boards";
import type {} from "@univerjs-pro/boards-mind/facade";
import { BoardDiagramTablePreset } from "@univerjs-pro/boards-table";
import type {} from "@univerjs-pro/boards-table/facade";
import type { FUniver } from "@univerjs/core/facade";
import { boardTextBody, withCurrentNames } from "../mentions.ts";
import { ToolInputError } from "./define.ts";

/*
 * What a program does with a whiteboard, through the Facade of Univer's Boards: read what is on it, add sticky notes,
 * shapes, text and connectors between them, and change or remove what is there, as a person does with the board's
 * toolbar. The Facade's own description of each element (its type, its kind of shape, its visible text, its bounds)
 * is what a program reads.
 */

export type Board = ReturnType<FUniver["createBoard"]>;

export class BoardError extends ToolInputError {}

/** The shapes a program draws, by the names of the SDK's shape presets: the common ones of a board's shape menu. */
export const shapes = [
  "rect",
  "roundRect",
  "ellipse",
  "diamond",
  "triangle",
  "parallelogram",
  "trapezoid",
  "hexagon",
  "octagon",
  "star5",
  "cloud",
  "heart",
  "rightArrow",
  "leftArrow",
  "upArrow",
  "downArrow",
  "can",
  "cube",
  "flowChartProcess",
  "flowChartDecision",
  "flowChartTerminator",
] as const;
/** The colors of the board's sticky notes, as its own toolbar offers them. */
export const stickyColors = {
  purple: "rgba(158, 109, 227, 0.3)",
  red: "rgba(254, 75, 75, 0.3)",
  orange: "rgba(255, 140, 81, 0.3)",
  green: "rgba(164, 220, 22, 0.3)",
  blue: "rgba(45, 174, 255, 0.3)",
  indigo: "rgba(58, 96, 247, 0.3)",
  pink: "rgba(242, 72, 166, 0.3)",
  gray: "rgba(153, 153, 153, 0.3)",
} as const;
const STICKY = { width: 180, height: 132 };
const SHAPE = { width: 160, height: 100 };
const TEXT = { width: 200, height: 64 };
/** The room left between something new and what is on the board already, as the Facade leaves it. */
const GAP = 80;
/** The most a call adds at once. */
const MOST = 200;

export function openBoard(api: FUniver, id: string, name: string, snapshot: unknown): Board {
  const data = (snapshot as IBoardData | undefined) ?? getBoardsEmptySnapshot(id, name);
  return api.createBoard({ ...data, id, name });
}

export interface BoardElementView {
  id: string;
  type: string;
  subtype?: string;
  text?: string;
  color?: string;
  left: number;
  top: number;
  width: number;
  height: number;
  /** For a connector: the elements it joins. */
  from?: string;
  to?: string;
}
export interface BoardView {
  name: string;
  elements: BoardElementView[];
}

/** Everything on the board, from back to front, as the Facade describes it. */
export function readBoard(board: Board, names?: ReadonlyMap<string, string>): BoardView {
  return {
    name: board.getName(),
    elements: board.describeElements().map((element) => {
      const { left = 0, top = 0, width = 0, height = 0 } = element.bounds ?? element.transform ?? {};
      const joined = element as { startElementId?: string; endElementId?: string };
      const named =
        names?.size && element.text?.includes("@")
          ? withCurrentNames(boardTextBody(board.getElement(element.id)), names)
          : undefined;
      const shape = element.type === "shape" ? board.getElement(element.id) : undefined;
      const color = shape && "shapeData" in shape ? shape.shapeData?.fill?.color : undefined;
      const cells =
        element.type === "table"
          ? board
              .getTable(element.id)
              ?.getValues()
              .map((row) => row.join(" | "))
              .join("\n")
          : undefined;
      const text = (cells ?? named?.dataStream.replace(/\r\n$/, "").replace(/\r/g, "\n") ?? element.text)
        ?.replaceAll("\u001e", "")
        .replaceAll("\u001f", "");
      return {
        id: element.id,
        type: element.type,
        ...(element.subtype ? { subtype: element.subtype } : {}),
        ...(text ? { text } : {}),
        left,
        top,
        width,
        height,
        ...(typeof color === "string" ? { color } : {}),
        ...(joined.startElementId ? { from: joined.startElementId } : {}),
        ...(joined.endElementId ? { to: joined.endElementId } : {}),
      };
    }),
  };
}

export const classRelations = [
  "association",
  "directedAssociation",
  "aggregation",
  "composition",
  "generalization",
  "realization",
  "dependency",
] as const;
export const cardinalities = ["one", "zeroOrOne", "oneOrMany", "zeroOrMany"] as const;
export interface NewItem {
  type: "sticky" | "shape" | "text" | "connector" | "class" | "entity" | "mindmap";
  rows?: string[][];
  feedback?: boolean;
  relation?: (typeof classRelations)[number] | "identifying" | "nonIdentifying";
  fromCardinality?: (typeof cardinalities)[number];
  toCardinality?: (typeof cardinalities)[number];
  /** A name the call's other items use for it, in `from` and `to`. */
  key?: string;
  text?: string;
  shape?: (typeof shapes)[number];
  color?: string;
  left?: number;
  top?: number;
  width?: number;
  height?: number;
  from?: string;
  to?: string;
}

// A complete graph on an empty board can be placed as a whole. Keep manual
// positions, loose notes and edits to an existing board exactly as supplied.
function diagram(items: NewItem[]) {
  const nodes = new Map<string, string>();
  const headings: number[] = [];
  const graph = new dagre.graphlib.Graph({ multigraph: true });
  graph.setGraph({ rankdir: "LR", ranksep: GAP, nodesep: 54, marginx: 32, marginy: 32 });
  for (const [index, item] of items.entries()) {
    if (!item || item.left !== undefined || item.top !== undefined) return;
    if (item.type === "connector") {
      const from = item.from && nodes.get(item.from);
      const to = item.to && nodes.get(item.to);
      if (!from || !to) return;
      // A retry must not advance the forward ranks.
      if (item.feedback) continue;
      graph.setEdge(from, to, { width: item.text ? 48 : 0, height: item.text ? 24 : 0 }, String(index));
      continue;
    }
    if (item.type === "text") {
      headings.push(index);
      continue;
    }
    if (!["shape", "class", "entity"].includes(item.type) || !item.key || nodes.has(item.key)) return;
    const decision = item.shape === "diamond" || item.shape === "flowChartDecision";
    const table = tableSize(item);
    const longest = (item.text ?? "").split("\n").reduce((length, line) => Math.max(length, line.length), 0);
    const width = table?.width ?? item.width ?? Math.max(decision ? 196 : 168, Math.min(320, longest * 16 + 32));
    const height = table?.height ?? item.height ?? (decision ? 116 : 72);
    if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) return;
    nodes.set(item.key, String(index));
    graph.setNode(String(index), { width, height });
  }
  if (!graph.edgeCount() || nodes.size < 2) return;
  dagre.layout(graph);
  // Fold long chains by rank so siblings keep their spacing and adjacent
  // rows meet at the same end. The SDK routes the bound connectors.
  const xs = [...new Set(graph.nodes().map((id) => graph.node(id).x))].sort((a, b) => a - b);
  const { width: span, height: depth } = graph.graph();
  if (!span || !depth) return;
  const rows = xs.length <= 5 || (nodes.size <= 9 && depth > 240) ? 1 : Math.ceil(xs.length / 5);
  // Avoid turning at a decision whose return would share the incoming
  // vertical port. Reserve the outside of the fold for longer returns.
  const returns = new Set(items.filter((item) => item.feedback).map((item) => item.from));
  const turning = Math.ceil(xs.length / rows);
  const atTurn = graph
    .nodes()
    .some((id) => xs.indexOf(graph.node(id).x) === turning && returns.has(items[Number(id)].key));
  const columns = atTurn ? turning + 1 : turning;
  const pitch = Math.max(...graph.nodes().map((id) => graph.node(id).width)) + GAP + 48;
  // A standalone title or layer captions should not disable graph layout.
  // Keep them in a band above the diagram, in the order the author supplied.
  const band = rows <= 1 ? span : columns * pitch;
  const captionWidth = (item: NewItem) =>
    item.width ?? Math.max(TEXT.width, Math.min(1000, (item.text?.length ?? 0) * 20 + 48));
  const slot = Math.max(band / Math.max(1, headings.length), ...headings.map((i) => captionWidth(items[i])));
  return items.map((item, index) => {
    if (item.type === "connector") return item;
    if (item.type === "text") {
      const width = captionWidth(item);
      return {
        ...item,
        width,
        height: item.height ?? TEXT.height,
        left: slot * headings.indexOf(index) + (slot - width) / 2,
        top: -(item.height ?? TEXT.height) - 12,
      };
    }
    const { x, y, width, height } = graph.node(String(index));
    if (rows <= 1) return { ...item, left: x - width / 2, top: y - height / 2, width, height };
    const rank = xs.indexOf(x);
    const row = Math.floor(rank / columns);
    const column = row % 2 ? columns - 1 - (rank % columns) : rank % columns;
    return {
      ...item,
      left: column * pitch + (pitch - width) / 2,
      top: row * (depth + GAP) + y - height / 2,
      width,
      height,
    };
  });
}

function tableSize(item: NewItem) {
  if (item.type === "class") return { width: 280, height: 150 };
  if (item.type === "entity") return { width: 440, height: 40 * (1 + (item.rows?.length ?? 0)) };
}

function insertTable(board: Board, item: NewItem, at: { left: number; top: number }) {
  const entity = item.type === "entity";
  const rows = item.rows;
  if (!item.text?.trim())
    throw new BoardError(
      "Missing text on " +
        item.type +
        " " +
        (item.key ?? "") +
        ". Include text for the title and rows for its contents.",
    );
  if (!rows?.length || (!entity && rows.length !== 2) || rows.some((row) => row.length !== (entity ? 3 : 1))) {
    throw new BoardError(
      entity
        ? "An entity needs a name and rows of key, field and type."
        : "A class needs a name and two single-cell rows for attributes and methods.",
    );
  }
  const diagramPreset = entity ? BoardDiagramTablePreset.ERDFull : BoardDiagramTablePreset.UMLClass;
  const table = board.insertTable({ ...at, diagramPreset });
  const size = table?.getStructure();
  if (!table || !size) throw new BoardError("The diagram table could not be inserted.");
  const values = [entity ? [item.text, "", ""] : [item.text], ...rows];
  if (size.rowCount < values.length) table.insertRows(size.rowCount - 1, values.length - size.rowCount, 40);
  if (size.rowCount > values.length) table.deleteRows(values.length, size.rowCount - 1);
  if (!table.setValues(values) || JSON.stringify(table.getValues()) !== JSON.stringify(values)) {
    throw new BoardError("The diagram table could not be filled.");
  }
  return table.getId();
}

interface Topic {
  text: string;
  children: Topic[];
}
function mindMap(item: NewItem, room: number) {
  if (!item.text || !item.rows?.length) throw new BoardError("A mind map needs a central topic and branch paths.");
  const root: Topic = { text: item.text, children: [] };
  let count = 1;
  for (const path of item.rows) {
    let parent = root;
    for (const text of path) {
      let child = parent.children.find((node) => node.text === text);
      if (!child) {
        if (++count > room) throw new BoardError("Too many mind map nodes.");
        child = { text, children: [] };
        parent.children.push(child);
      }
      parent = child;
    }
  }
  return { root, count };
}

const finite = (value: unknown) => value === undefined || (typeof value === "number" && Number.isFinite(value));

/**
 * Adds items to the board in order. One without a position goes to the right of what is there, as a person's next
 * note would. A connector joins two elements by their ids, or by the keys of items added before it in the same call.
 * Answers with the board afterwards and the ids the items got.
 */
export function addToBoard(board: Board, items: NewItem[]) {
  if (!Array.isArray(items) || !items.length) throw new BoardError("items must list at least one thing to add.");
  if (items.length > MOST) throw new BoardError(`At most ${MOST} items are added at once.`);
  const keys = new Map<string, string>();
  const added: string[] = [];
  const idOf = (given: string | undefined, which: string, index: number) => {
    const id = given === undefined ? undefined : (keys.get(given) ?? given);
    if (!id || !board.getElement(id))
      throw new BoardError(
        `Item ${index + 1}: ${which} names no element on the board. Give an id office.board.read lists, or the key of an item added before it.`,
      );
    return id;
  };
  // Shared branch prefixes count once. Bound the expansion across the entire batch.
  let room = MOST - items.length;
  const maps = items.map((item) => {
    if (item?.type !== "mindmap") return;
    const { root, count } = mindMap(item, room + 1);
    room -= count - 1;
    return root;
  });
  const layout = board.describeElements().length ? undefined : diagram(items);
  const rowReturns = new Map<string, { x: number; target: number; y: number }>();
  if (layout) {
    const nodes = new Map(layout.map((node) => [node.key, node]));
    for (const edge of layout) {
      if (!edge.feedback || !edge.from || !edge.to) continue;
      const from = nodes.get(edge.from);
      const to = nodes.get(edge.to);
      if (from?.left === undefined || to?.left === undefined || from.top === undefined || to.top === undefined)
        continue;
      const y = from.top + (from.height ?? 0) / 2;
      if (y === to.top + (to.height ?? 0) / 2) rowReturns.set(edge.from, { x: from.left, target: to.left, y });
    }
  }
  (layout ?? items).forEach((item, index) => {
    if (!item || typeof item !== "object") throw new BoardError(`Item ${index + 1} is not an object.`);
    if (![item.left, item.top, item.width, item.height].every(finite))
      throw new BoardError(`Item ${index + 1}: left, top, width and height are numbers.`);
    if (item.key !== undefined && keys.has(item.key))
      throw new BoardError(`Item ${index + 1}: the key ${item.key} is used twice.`);
    const size = tableSize(item) ?? (item.type === "sticky" ? STICKY : item.type === "text" ? TEXT : SHAPE);
    const width = item.width ?? size.width;
    const height = item.height ?? size.height;
    const place = () => {
      if (item.left !== undefined && item.top !== undefined) return { left: item.left, top: item.top };
      const free = board.getNextAvailableBounds({ width, height, gap: GAP });
      return { left: item.left ?? free?.left ?? 0, top: item.top ?? free?.top ?? 0 };
    };
    let id: string | undefined;
    switch (item.type) {
      case "class":
      case "entity":
        id = insertTable(board, item, place());
        break;
      case "mindmap":
        id = board.insertMindMap({ ...place(), root: maps[index]! })?.getId();
        break;
      case "sticky": {
        const color = item.color ?? "blue";
        const fill = (stickyColors as Record<string, string>)[color];
        if (!fill) throw new BoardError(`Item ${index + 1}: a sticky note is ${Object.keys(stickyColors).join(", ")}.`);
        const element = createBoardStickyElement({ ...place(), width, height, fillColor: fill });
        if (!board.addElement(element)) throw new BoardError(`Item ${index + 1} could not be added.`);
        if (item.text) board.getShape(element.id)?.getText().setText(item.text);
        id = element.id;
        break;
      }
      case "shape": {
        const shape = item.shape ?? "roundRect";
        if (!(shapes as readonly string[]).includes(shape))
          throw new BoardError(`Item ${index + 1}: the shapes are ${shapes.join(", ")}.`);
        const { left, top } = place();
        id = board.insertShapeAtPoint({
          point: { x: left, y: top },
          shapeType: shape,
          width,
          height,
          ...(item.text ? { text: item.text } : {}),
          ...(item.color ? { fillColor: item.color } : {}),
        })?.id;
        break;
      }
      case "text": {
        if (!item.text) throw new BoardError(`Item ${index + 1}: text needs its text.`);
        id = board.insertText({ ...place(), width, height, text: item.text })?.id;
        break;
      }
      case "connector": {
        const from = idOf(item.from, "from", index);
        const to = idOf(item.to, "to", index);
        if (item.relation === "identifying" || item.relation === "nonIdentifying") {
          if (!item.fromCardinality || !item.toCardinality)
            throw new BoardError("An ER relation needs cardinalities at both ends.");
          id = board.insertEntityRelation({
            type: item.relation,
            label: item.text,
            start: { elementId: from, cardinality: item.fromCardinality },
            end: { elementId: to, cardinality: item.toCardinality },
          })?.id;
          break;
        }
        if (item.relation) {
          id = board.insertClassRelation({
            type: item.relation,
            name: item.text,
            start: { elementId: from },
            end: { elementId: to },
          })?.id;
          break;
        }
        // Keep returns out of the forward corridor when a long chain folds.
        // Bind sides to shapes so subsequent dragging still keeps the edges.
        const start = item.feedback && layout ? board.getElementBounds(from) : undefined;
        const end = item.feedback && layout ? board.getElementBounds(to) : undefined;
        const back = start && end ? start.top > end.top + end.height : false;
        // A shorter return inside another return uses the opposite side.
        const row = item.feedback && item.from ? rowReturns.get(item.from) : undefined;
        const nested =
          row &&
          [...rowReturns.values()].some(
            (outer) =>
              outer.y === row.y &&
              (row.x > row.target
                ? outer.x > row.x && outer.target < row.target
                : outer.x < row.x && outer.target > row.target),
          );
        id = board.insertConnector({
          ...(start && end
            ? {
                start: { elementId: from, side: nested ? "bottom" : "top", position: 0.5 },
                end: { elementId: to, side: back || nested ? "bottom" : "top", position: 0.5 },
                routing: "orthogonal",
              }
            : { fromElementId: from, toElementId: to }),
          labelText: item.text,
          style: { endMarker: { type: "filledTriangle", size: "lg" } },
        })?.id;
        break;
      }
      default:
        throw new BoardError(`Item ${index + 1}: unknown board item type.`);
    }
    if (!id) throw new BoardError(`Item ${index + 1} could not be added.`);
    if (item.key !== undefined) keys.set(item.key, id);
    added.push(id);
  });
  if (layout) {
    const feedback = added.filter((_, i) => items[i].type === "connector" && items[i].feedback);
    // Captions already have a header band. They are not isolated graph
    // nodes and must not be redistributed into the component ranks.
    const graph = added.filter((_, i) => items[i].type !== "text");
    return { ...readPlannedBoard(board, feedback, graph), added };
  }
  return { ...readBoard(board), added };
}

// The headless editor has no rendered text metrics. Use the SDK's graph
// planner directly when the Facade reports that its renderer is unavailable.
// Keep the folded layout for chains that exceed a readable canvas width.
function readPlannedBoard(board: Board, feedbackConnectorIds: string[], elementIds: string[]) {
  const options = { mode: "graph", direction: "horizontal", feedbackConnectorIds, elementIds } as const;
  let plan = board.planLayout(options);
  const data = board.getData();
  const page = data.pages[data.activePageId ?? data.pageOrder[0]];
  if (page && plan.diagnostics.some((issue) => issue.code === "layout-renderer-unavailable")) {
    const source = Object.fromEntries(
      Object.entries(page.elements).map(([elementId, element]) => [
        elementId,
        {
          unitId: data.id,
          subUnitId: page.id,
          elementId,
          element,
          hidden: false,
          transform: element.transform && toBoardBridgeElementTransform(element.transform),
        },
      ]),
    );
    plan = planBoardGraphLayout(data.id, page.id, source, options);
  }
  const wide = plan.patches.some(({ transform }) => transform && (transform.left ?? 0) + (transform.width ?? 0) > 2400);
  const current = page && plan.pageId === page.id && plan.status === "ready" && !wide;
  const applied = current && (!plan.patches.length || board.applyLayoutPlan(plan));
  // An automatic return across the top row has only its endpoints in the saved
  // bounds. Give the bend real geometry so printing includes its label as well.
  if (feedbackConnectorIds.length === 1) {
    const { elements } = readBoard(board);
    const edge = elements.find((item) => item.id === feedbackConnectorIds[0]);
    const from = elements.find((item) => item.id === edge?.from);
    const to = elements.find((item) => item.id === edge?.to);
    const top = Math.min(...elements.filter((item) => item.type !== "connector").map((item) => item.top));
    if (edge && from && to && from.top === top && to.top === top && edge.top === top && edge.height <= 1) {
      board.setConnectorConnection(edge.id, {
        waypoints: [from, to].map((node, index) => ({
          id: edge.id + "-" + index,
          kind: "manual",
          x: node.left + node.width / 2,
          y: top - GAP,
        })),
      });
    }
  }
  return {
    ...readBoard(board),
    layout: {
      method: applied ? "graph" : "fallback",
      diagnostics: wide ? ["canvas-width"] : plan.diagnostics.map((issue) => issue.code),
      feedback: plan.metrics.feedbackConnectorCount,
    },
  };
}

export const boardChanges = ["set_text", "move", "resize", "set_color", "delete"] as const;
export type BoardChange = (typeof boardChanges)[number];

/** Changes one element of the board: its text, its place, its size or its color, or removes it. */
export function changeBoard(
  board: Board,
  change: BoardChange,
  given: {
    element?: string;
    text?: string;
    left?: number;
    top?: number;
    width?: number;
    height?: number;
    color?: string;
  },
) {
  const element = given.element ? board.getElement(given.element) : null;
  if (!element) throw new BoardError("Name the element in `element`, by an id office.board.read lists.");
  if (![given.left, given.top, given.width, given.height].every(finite))
    throw new BoardError("left, top, width and height are numbers.");
  const id = element.id;
  switch (change) {
    case "set_text": {
      if (typeof given.text !== "string") throw new BoardError("Give the text in `text`.");
      if (element.type === "text") board.setTextContent(id, given.text);
      else if (element.type === "connector") board.setConnectorLabelText(id, given.text);
      else {
        const shape = board.getShape(id);
        if (!shape) throw new BoardError(`A ${element.type} holds no text a program can set here.`);
        shape.getText().setText(given.text);
      }
      break;
    }
    case "move":
      if (given.left === undefined && given.top === undefined)
        throw new BoardError("Give the new place in `left` and `top`.");
      board.setElementTransform(id, {
        ...(given.left !== undefined ? { left: given.left } : {}),
        ...(given.top !== undefined ? { top: given.top } : {}),
      });
      break;
    case "resize":
      if (given.width === undefined && given.height === undefined)
        throw new BoardError("Give the new size in `width` and `height`.");
      if ((given.width ?? 1) <= 0 || (given.height ?? 1) <= 0) throw new BoardError("A size is more than 0.");
      board.setElementTransform(id, {
        ...(given.width !== undefined ? { width: given.width } : {}),
        ...(given.height !== undefined ? { height: given.height } : {}),
      });
      break;
    case "set_color": {
      const shape = board.getShape(id);
      if (!shape || !given.color)
        throw new BoardError(
          shape
            ? "Give the color in `color`, such as #fbbc04 or a sticky note's blue."
            : `A ${element.type} has no fill to color.`,
        );
      shape.setSolidFill((stickyColors as Record<string, string>)[given.color] ?? given.color);
      break;
    }
    case "delete":
      board.removeElement(id);
      break;
    default:
      throw new BoardError(`${String(change)} is not a change. The changes are ${boardChanges.join(", ")}.`);
  }
  return readBoard(board);
}

/** The few lines a file list shows of a board: the text on it. */
export const previewOf = (board: Board) =>
  readBoard(board)
    .elements.flatMap((element) => (element.text ? [element.text.replace(/\s+/g, " ").slice(0, 60)] : []))
    .slice(0, 6)
    .join("\n");
