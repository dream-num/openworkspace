import assert from "node:assert/strict";
import { test } from "node:test";
import { argumentsOf, compareCatalogs } from "@open-workspace/intl/messages";
import { externalMailModes } from "@open-workspace/mail-contracts";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";

test("Mail's Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // The others translate texts whose English is kept in code: the app's name and what it does, and the Admin page's name.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^mail\.(app|kind|template|menu|admin\.mail\.settings)\./);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});

test("Mail setup step names, locations, route explanations and statuses exist in both languages", () => {
  const groups = {
    step: ["pick", "connect", "domain", "receive", "send", "notify", "review"],
    at: ["ows", "dns", "provider", "network", "filter", "relay"],
    node: ["outside", "gateway", "ingress", "scan", "inbox", "member", "recipient", "relay"],
    employee: ["hosted", "existing", "notices"],
    route: ["off", "server", "smtp"],
  };
  const ids = Object.entries(groups).flatMap(([prefix, names]) => names.map(name => `${prefix}.${name}`));
  ids.push(...groups.step.map(name => `heading.${name}`), ...groups.employee.flatMap(name => [name, `${name}Hint`]));
  ids.push(...["gateway", "scan", "direct", "internal", "relay"].flatMap(name => [name, `${name}Help`]));
  ids.push("ready", "not_configured", "failing", "imapExample", "smtpExample");
  for (const catalog of [english, chinese]) {
    for (const id of ids) assert.ok(Object.hasOwn(catalog, `mail.setup.${id}`), id);
    for (const mode of externalMailModes) assert.ok(Object.hasOwn(catalog, `mail.routing.${mode}`), mode);
  }
});
