import assert from "node:assert/strict";

export type NotificationDelivery = {
  id: string;
  user: string;
  app: string;
  category: string;
  type: string;
  listed: boolean;
  day: number;
};

export type NotificationAudit = {
  rows: NotificationDelivery[];
  unmatched: number;
  visible: number;
};

// Use the actual commit order, including setup in month one. A reminder
// can outlive its source, or disappear before the monthly inbox inspection.
export function monthlyNotifications(current: NotificationAudit, prior: NotificationDelivery[]) {
  assert.equal(current.unmatched, 0, "A listed notification was absent from the delivery history");
  assert.deepEqual(current.rows.slice(0, prior.length), prior, "The delivery history changed");
  const fresh = current.rows.slice(prior.length);
  function counts(key: (row: NotificationDelivery) => string) {
    const result = new Map<string, number>();
    for (const row of fresh) {
      const k = key(row);
      result.set(k, (result.get(k) ?? 0) + 1);
    }
    return Object.fromEntries(result);
  }
  const reviews = fresh.filter((row) => row.type === "copilot.learning.assets").length;
  const recommendations = fresh.filter(
    (row) =>
      row.type === "models.learning" ||
      (row.type.startsWith("copilot.learning.") && row.type !== "copilot.learning.assets"),
  ).length;
  const byPerson = Object.values(counts((row) => row.user)).toSorted((a, b) => a - b);
  return {
    notices: fresh.length,
    reviews,
    recommendations,
    otherNotices: fresh.length - reviews - recommendations,
    listed: fresh.filter((row) => row.listed).length,
    atClose: current.visible,
    recipients: byPerson.length,
    busiest: byPerson.at(-1) ?? 0,
    byApp: counts((row) => row.app),
    byCategory: counts((row) => row.app + "/" + row.category),
  };
}
