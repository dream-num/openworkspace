import { token } from "@open-workspace/server-core/module";

export interface PreservedMaterial {
  workspace: string;
  projectId: string;
  bindingId: string;
  fileId: string;
  revision: string;
  digest: string;
  payload: string;
  sourceOwner?: string | null;
  sourceDrive?: string | null;
}

export interface ProjectMaterials {
  insert(material: PreservedMaterial, chunks?: string[]): Promise<void>;
  /** Replace only the encoding of a verified legacy upload, unless it has already changed or gone away. */
  repack(material: PreservedMaterial, previousDigest: string, chunks: string[]): Promise<void>;
  chunks(workspace: string, projectId: string, bindingId: string, start: number, count: number): Promise<string[]>;
  find(workspace: string, projectId: string, bindingId: string): Promise<PreservedMaterial | undefined>;
  savedIds(workspace: string, projectId: string): Promise<string[]>;
  release(workspace: string, projectId: string, bindingId: string): Promise<void>;
}

export const PROJECT_MATERIALS = token<ProjectMaterials>(
  "projects.materials",
  "Immutable snapshots of linked file revisions",
);
