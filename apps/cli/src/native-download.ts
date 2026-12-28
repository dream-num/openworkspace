// Each prebuilt asset gets its own idle deadline, including the wait for response headers.
export async function fetchNativeAsset(
  fetcher: typeof fetch,
  url: Parameters<typeof fetch>[0],
  idleMs: number,
  redirect?: RequestInit["redirect"],
) {
  const controller = new AbortController();
  const abort = () => controller.abort(new Error("The native download stopped making progress."));
  let timer = setTimeout(abort, idleMs).unref();
  try {
    const response = await fetcher(url, { signal: controller.signal, redirect });
    if (!response.ok || !response.body) {
      clearTimeout(timer);
      return response;
    }
    const progress = new TransformStream<Uint8Array, Uint8Array>({
      transform(chunk, stream) {
        if (chunk.byteLength) {
          clearTimeout(timer);
          timer = setTimeout(abort, idleMs).unref();
        }
        stream.enqueue(chunk);
      },
    });
    // The readable side forwards failures to the existing digest and size checks.
    const stop = () => clearTimeout(timer);
    void response.body.pipeTo(progress.writable, { signal: controller.signal }).then(stop, stop);
    return new Response(progress.readable, { headers: response.headers, status: response.status });
  } catch (error) {
    clearTimeout(timer);
    throw error;
  }
}
