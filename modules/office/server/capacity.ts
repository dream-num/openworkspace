import { WorkspaceError } from "@open-workspace/core/errors";

// The OS reports available memory across processes (and the cgroup limit where supported).
// Shed speculative work first. Never gate an in-progress save or receipt on the next admission.
const reserveMiB = { cover: 1024, exchange: 768, create: 512, editor: 384 } as const;

export function officeBusy() {
  return new WorkspaceError("rate_limited", "Office is busy. Try again shortly.", { retryAfter: 2, retryable: true });
}

export function hasOfficeCapacity(kind: keyof typeof reserveMiB, available = process.availableMemory) {
  return available() >= reserveMiB[kind] * 1024 ** 2;
}

export function checkOfficeCapacity(kind: keyof typeof reserveMiB, available = process.availableMemory) {
  if (!hasOfficeCapacity(kind, available)) throw officeBusy();
}
