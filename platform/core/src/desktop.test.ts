import assert from "node:assert/strict";
import { test } from "node:test";
import { desktopInstallerName, desktopWorkspaceLink } from "./desktop.ts";

test("the Windows installer's name says which workspace gives it out", () => {
  const names: [string, string | undefined][] = [
    ["https://work.example.com", "Open-Workspace-work.example.com-setup.exe"],
    ["https://work.example.com:8443/", "Open-Workspace-work.example.com_8443-setup.exe"],
    ["http://192.168.1.20:3010", "Open-Workspace-192.168.1.20_3010_http-setup.exe"],
    ["http://work.lan", "Open-Workspace-work.lan_http-setup.exe"],
    // What no file on Windows could be called, or what is no web address.
    ["http://[::1]:3010", undefined],
    ["ftp://work.example.com", undefined],
    ["work.example.com", undefined],
  ];
  for (const [origin, name] of names) assert.equal(desktopInstallerName(origin), name, origin);
});

test("the link that names a workspace carries its address and nothing else", () => {
  const link = new URL(desktopWorkspaceLink("https://work.example.com:8443"));
  assert.deepEqual([link.protocol, link.host], ["open-workspace:", "workspace"]);
  assert.deepEqual([...link.searchParams], [["server", "https://work.example.com:8443"]]);
});
