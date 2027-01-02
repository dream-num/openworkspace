import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rename, rm, rmdir, writeFile } from "node:fs/promises";
import { connect, createServer } from "node:net";
import { join } from "node:path";

// The archive runs as the signed-in user. A second launcher can follow the original host without
// opening its database or taking the desktop's saved session to an unrelated process on the same port.
// There are no commands on this channel, only a proof of ownership and a lifetime.
export async function keepHost(data, ready, idle) {
  const file = join(data, "local-host.json");
  const id = randomUUID();
  // A request from the local uninstaller applies only to this instance. A later start ignores it.
  const stop = join(data, "stop-" + id);
  // Unix socket paths are short (104 bytes on macOS). The private directory also protects
  // the socket when the user's application data directory is on another file system.
  const directory = process.platform === "win32" ? undefined : await mkdtemp("/tmp/ows-");
  const path = directory ? join(directory, "host") : "\\\\.\\pipe\\ows-" + id;
  const ticket = randomUUID();
  const proof = randomUUID();
  let clients = 0;
  const listener = createServer((socket) => {
    let attached = false;
    socket.on("error", () => socket.destroy());
    socket.on("close", () => {
      if (!attached) return;
      clients--;
      if (clients === 0) idle();
    });
    socket.setTimeout(2500, () => socket.destroy());
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk;
      if (request.length < ticket.length + 1) return;
      if (attached || request !== ticket + "\n") return socket.destroy();
      attached = true;
      clients++;
      socket.setTimeout(0);
      socket.write(proof + "\n");
    });
  });
  function close() {
    listener.close();
    if (directory) return rmdir(directory).catch(() => {});
  }
  try {
    await new Promise((resolve, reject) => listener.once("error", reject).listen(path, resolve));
    await writeFile(file + ".new", JSON.stringify({ path, ticket, proof, stop: id, ...ready }), { mode: 0o600 });
    await rename(file + ".new", file);
  } catch (error) {
    await close();
    throw error;
  }
  return {
    attached: () => clients > 0,
    stopRequested: () => existsSync(stop),
    async close() {
      await close();
      await rm(file, { force: true });
      await rm(stop, { force: true });
    },
  };
}

export async function followHost(data, address, version) {
  let host;
  try {
    host = JSON.parse(await readFile(join(data, "local-host.json"), "utf8"));
  } catch {
    return;
  }
  if (
    host?.address !== address ||
    host.version !== version ||
    typeof host.path !== "string" ||
    !host.proof ||
    !host.ticket
  )
    return;
  return new Promise((resolve) => {
    const socket = connect(host.path);
    socket.once("connect", () => socket.write(host.ticket + "\n"));
    const stop = () => {
      socket.destroy();
      resolve(undefined);
    };
    socket.on("error", stop).once("close", stop).setTimeout(2500, stop);
    let answer = "";
    socket.on("data", (chunk) => {
      answer += chunk;
      if (answer.length > host.proof.length + 1) return stop();
      if (!answer.endsWith("\n")) return;
      if (answer !== host.proof + "\n") return stop();
      socket.setTimeout(0);
      resolve(socket);
    });
  });
}
