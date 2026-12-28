// A separate equipment rental cohort. Keep the earlier finance comparison
// reproducible and never share its workspace, messages or ballots.
export const field = process.env.EVAL_IMPACT === "1";
export const depots = [
  ["Rentals", "Rental extensions", "Damage waivers", "Daily rates", "Deposit holds"],
  ["Maintenance", "Repair orders", "Downtime credits", "Parts quotas", "Repair estimates"],
  ["Inspection", "Defect levels", "Inspection dates", "Meter readings", "Service tags"],
  ["Transport", "Pickup windows", "Return trips", "Vehicle capacity", "Route permits"],
  ["Warranty", "Claim codes", "Warranty periods", "Return labels", "Replacement units"],
];
export const occupations = [
  "rental dispatcher",
  "fleet scheduler",
  "parts planner",
  "workshop foreman",
  "field technician",
  "relief operator",
  "shift supervisor",
  "safety inspector",
  "warranty examiner",
  "regional manager",
];
export const shifts = [
  "Workshop handover",
  "Collection briefing",
  "Repair deadlines",
  "Breakdown response",
  "Project review",
  "Channel review",
  "Agenda preparation",
  "Weekly return checklist",
  "Weekly route planning",
];
export const claim = (department: string) => department + (field ? " repair authorization" : " expenses");
export function evidenceText(text: string) {
  if (!field) return text;
  return text
    .replaceAll("settled invoices", "returned machines")
    .replaceAll("vendors", "depots")
    .replaceAll("distributors", "workshops")
    .replaceAll("rebate", "service credit")
    .replaceAll("Rebate", "Service credit")
    .replaceAll("Finance", "Warranty")
    .replaceAll("Legal", "Inspection")
    .replaceAll("3200", "2700")
    .replaceAll("6500", "5400")
    .replaceAll("6%", "4%")
    .replaceAll("9%", "8%");
}
