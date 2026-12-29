import { isWorkspaceError, WorkspaceError } from "@open-workspace/core/errors";
import type { OfficeJob, OfficeResult } from "./computation.ts";
import { ToolInputError } from "./tools/define.ts";

// IPC carries only the input and the answer. Storage credentials, permissions and commits stay in OWS.
async function compute(job: OfficeJob): Promise<OfficeResult> {
  try {
    if (job.kind === "create") {
      const { initialContent } = await import("./tools/initial-content.ts");
      return { content: await initialContent(job.license, job.file, job.input) };
    }
    const { convertCover } = await import("./covers/convert.ts");
    return { bytes: await convertCover(job) };
  } catch (error) {
    if (isWorkspaceError(error)) return { error: error.toBody() };
    if (error instanceof ToolInputError)
      return { error: new WorkspaceError("invalid_input", error.message, error.guidance).toBody() };
    return {
      error:
        job.kind === "cover"
          ? { code: "invalid_input", message: "This Office file could not be converted for a cover." }
          : { code: "internal", message: "The Office editor could not prepare this document." },
    };
  }
}

process.once("disconnect", () => process.exit(0));
process.on("message", async (job: OfficeJob) => {
  const answer = await compute(job);
  process.send!({ answer, peakBytes: process.resourceUsage().maxRSS * 1024 });
});
