import type { PreservedMaterial, ProjectMaterials } from "@open-workspace/projects-server/material-repository";
import { repositoryOf as postgresRepositoryOf } from "./postgres/database.ts";
import type { PostgresDatabase } from "./postgres/database.ts";
import { repositoryOf as sqliteRepositoryOf } from "./sqlite/database.ts";
import type { SqliteDatabase } from "./sqlite/database.ts";

interface Store extends Omit<ProjectMaterials, "insert" | "repack"> {
  insert(material: PreservedMaterial): Promise<void>;
  update(material: PreservedMaterial, previousDigest: string): Promise<boolean>;
  add(material: PreservedMaterial, position: number, payload: string): Promise<void>;
  atomically<T>(work: (repository: Store) => Promise<T>): Promise<T>;
}

function materials(store: Store): ProjectMaterials {
  async function write(material: PreservedMaterial, chunks: string[], previous?: string) {
    await store.atomically(async (transaction) => {
      if (previous === undefined) await transaction.insert(material);
      else if (!(await transaction.update(material, previous))) return;
      for (const [position, payload] of chunks.entries()) await transaction.add(material, position, payload);
    });
  }
  return {
    insert: (row, chunks) => (chunks?.length ? write(row, chunks) : store.insert(row)),
    repack: (row, previous, chunks) => write(row, chunks, previous),
    find: store.find,
    chunks: store.chunks,
    savedIds: store.savedIds,
    release: store.release,
  };
}

function queries(param: (n: number) => string) {
  const project = `workspace_id = ${param(1)} AND project_id = ${param(2)}`;
  const one = project + " AND binding_id = " + param(3);
  return {
    insert: `INSERT INTO project_material_versions (workspace_id, project_id, binding_id, file_id, revision, digest, payload, source_owner, source_drive)
      VALUES (${Array.from({ length: 9 }, (_, i) => param(i + 1)).join(", ")})`,
    update: `UPDATE project_material_versions SET digest = ${param(1)}, payload = ${param(2)}
      WHERE workspace_id = ${param(3)} AND project_id = ${param(4)} AND binding_id = ${param(5)} AND digest = ${param(6)}`,
    add: `INSERT INTO project_material_chunks (workspace_id, project_id, binding_id, position, payload)
      VALUES (${Array.from({ length: 5 }, (_, i) => param(i + 1)).join(", ")})`,
    chunks: `SELECT payload FROM project_material_chunks WHERE ${one}
      AND position >= ${param(4)} AND position < ${param(5)} ORDER BY position`,
    find: `SELECT workspace_id AS workspace, project_id AS "projectId", binding_id AS "bindingId", file_id AS "fileId",
      revision, digest, payload, source_owner AS "sourceOwner", source_drive AS "sourceDrive" FROM project_material_versions WHERE ${one}`,
    savedIds: `SELECT binding_id FROM project_material_versions WHERE ${project}`,
    release: `DELETE FROM project_material_versions WHERE ${one}`,
  };
}

const values = (m: PreservedMaterial) => [
  m.workspace,
  m.projectId,
  m.bindingId,
  m.fileId,
  m.revision,
  m.digest,
  m.payload,
  m.sourceOwner ?? null,
  m.sourceDrive ?? null,
];

export function sqliteProjectMaterials(database: SqliteDatabase): ProjectMaterials {
  const sql = queries(() => "?");
  const insert = database.prepare(sql.insert);
  const update = database.prepare(sql.update);
  const add = database.prepare(sql.add);
  const chunks = database.prepare(sql.chunks);
  const find = database.prepare(sql.find);
  const saved = database.prepare(sql.savedIds);
  const release = database.prepare(sql.release);
  return materials(
    sqliteRepositoryOf<Store>(database, {
      insert: (m) => {
        insert.run(...values(m));
      },
      update: (m, previous) =>
        update.run(m.digest, m.payload, m.workspace, m.projectId, m.bindingId, previous).changes === 1,
      add: (m, position, payload) => {
        add.run(m.workspace, m.projectId, m.bindingId, position, payload);
      },
      chunks: (workspace, project, id, start, count) =>
        (chunks.all(workspace, project, id, start, start + count) as { payload: string }[]).map((row) => row.payload),
      find: (workspace, project, id) => {
        const row = find.get(workspace, project, id) as PreservedMaterial | undefined;
        if (!row) return undefined;
        // The SQLite driver also returns query metrics. Expose only the material columns.
        const { projectId, bindingId, fileId, revision, digest, payload, sourceOwner, sourceDrive } = row;
        return { workspace, projectId, bindingId, fileId, revision, digest, payload, sourceOwner, sourceDrive };
      },
      savedIds: (workspace, project) =>
        (saved.all(workspace, project) as { binding_id: string }[]).map((row) => String(row.binding_id)),
      release: (workspace, project, id) => {
        release.run(workspace, project, id);
      },
    }),
  );
}

export function postgresProjectMaterials(database: PostgresDatabase): ProjectMaterials {
  const sql = queries((i) => "$" + i);
  return materials(
    postgresRepositoryOf<Store>(
      database,
      {
        insert: async (on, m) => {
          await on.query(sql.insert, values(m));
        },
        update: async (on, m, previous) =>
          (await on.query(sql.update, [m.digest, m.payload, m.workspace, m.projectId, m.bindingId, previous]))
            .rowCount === 1,
        add: async (on, m, position, payload) => {
          await on.query(sql.add, [m.workspace, m.projectId, m.bindingId, position, payload]);
        },
        chunks: async (on, workspace, project, id, start, count) =>
          (await on.query<{ payload: string }>(sql.chunks, [workspace, project, id, start, start + count])).rows.map(
            (row) => row.payload,
          ),
        find: async (on, workspace, project, id) =>
          (await on.query<PreservedMaterial>(sql.find, [workspace, project, id])).rows[0],
        savedIds: async (on, workspace, project) =>
          (await on.query<{ binding_id: string }>(sql.savedIds, [workspace, project])).rows.map(
            (row) => row.binding_id,
          ),
        release: async (on, workspace, project, id) => {
          await on.query(sql.release, [workspace, project, id]);
        },
      },
      { lock: "project-materials" },
    ),
  );
}
