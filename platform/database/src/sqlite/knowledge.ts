import type { ResourceRef } from "@open-workspace/core/resource";
import type { KnowledgeRepository, ResourceIndex } from "@open-workspace/knowledge-server/repository";
import { collectPage } from "@open-workspace/server-core/tasks";
import { load } from "sqlite-vec";
import { searchStore } from "../knowledge-search.ts";
import { knowledgeRepository, rankedPassages, resourceRevision, sqliteMatch, usableVector } from "../knowledge.ts";
import type { Argument, IndexSql, Row } from "../knowledge.ts";
import { repositoryOf, withTransactionReads } from "./database.ts";
import type { SqliteDatabase } from "./database.ts";

export function sqliteKnowledge(database: SqliteDatabase) {
  // SQLite binds positional placeholders in appearance order; the shared queries can reuse a numbered PostgreSQL parameter.
  function statement(sql: string, values: Argument[]) {
    const args: Argument[] = [];
    const source = sql.replace(/\$(\d+)/g, (_, index: string) => {
      args.push(values[Number(index) - 1]);
      return "?";
    });
    return { query: database.prepare(source), args };
  }
  const statements = {
    rows(source: string, values: Argument[]) {
      const { query, args } = statement(source, values);
      return query.all(...args) as Row[];
    },
    write(source: string, values: Argument[]) {
      const { query, args } = statement(source, values);
      query.run(...args);
    },
  };
  const sql = repositoryOf<IndexSql>(database, statements);
  let vectorsLoaded = false;
  const repository = knowledgeRepository(
    sql,
    (query, store) => {
      if (usableVector(query.vector) && !vectorsLoaded) {
        load(database);
        vectorsLoaded = true;
      }
      return rankedPassages(store, query, "sqlite");
    },
    "sqlite",
    (_workspace, write) => sql.atomically((tx) => withTransactionReads(database, () => write(tx))),
  );
  // Amortize the reservation and commit across short originals while
  // keeping large documents out of a shared write transaction below.
  const pageSize = 8;
  repository.publicationPageSize = pageSize;
  // Amortize SQLite commits without bypassing the generation, scope,
  // revision history or graph checks made by the regular writer.
  const reserve = collectPage<ResourceRef, { generation: number; checkpoint?: string }>(
    pageSize,
    (_workspace, resources) =>
      repository.bitemporalAtomically!(async (tx) => {
        const result = [];
        for (const ref of resources)
          result.push({ generation: await tx.begin(ref), checkpoint: await tx.checkpoint(ref) });
        return result;
      }),
    queueMicrotask,
  );
  type Publication = { resource: ResourceRef; generation: number; index: ResourceIndex };
  const write = (tx: KnowledgeRepository, item: Publication) => tx.replace(item.resource, item.generation, item.index);
  const publish = collectPage<Publication, boolean>(
    pageSize,
    (_workspace, items) =>
      repository.bitemporalAtomically!(async (tx) => {
        const result = [];
        for (const item of items) result.push(await write(tx, item));
        return result;
      }),
    queueMicrotask,
  );
  repository.reserve = (resource) => reserve(resource.workspace, resource);
  repository.publish = async (resource, generation, index) => {
    // Do not hold a whole page behind a large document.
    if (
      index.passages.length > 2 ||
      index.passages.some((p) => p.words.length > 512) ||
      (index.facts?.length ?? 0) + (index.citedFacts?.length ?? 0) > 8
    )
      return repository.replace(resource, generation, index);
    try {
      return await publish(resource.workspace, { resource, generation, index });
    } catch {
      // The page rolled back. Isolate an invalid sibling, checking the
      // original reservation again in case an edit arrived meanwhile.
      return repository.replace(resource, generation, index);
    }
  };
  // The access clock must advance in the same transaction as the grant.
  repository.refreshSearchAcl = searchStore(
    repositoryOf<IndexSql>(database, statements, { joins: true }),
  ).refreshSearchAcl;
  repository.lexicalResources = async (query) => {
    const values = [query.workspace, sqliteMatch(query.words)];
    const module = query.module ? " AND p.module=$" + values.push(query.module) : "";
    const rows = await sql.rows(
      `SELECT DISTINCT p.resource_key,m.passage_revision FROM knowledge_fts JOIN knowledge_passages p ON p.rowid=knowledge_fts.rowid
      JOIN knowledge_resources m ON m.workspace_id=p.workspace_id AND m.resource_key=p.resource_key
      WHERE p.workspace_id=$1 AND knowledge_fts MATCH $2${module}`,
      values,
    );
    return rows.map((row) => resourceRevision(query.workspace, row));
  };
  return repository;
}
