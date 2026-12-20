import type { FormTemplateDefinition } from "./types.ts";

// The manifest needs titles for Admin without loading questions, answer keys or artwork.
export const formStarterTitles = {
  "event-registration": { name: "Event registration", category: "events" },
  "customer-feedback": { name: "Customer feedback", category: "feedback" },
  "expense-request": { name: "Expense & purchase order", category: "operations" },
  "knowledge-quiz": { name: "Knowledge assessment quiz", category: "education" },
  "employee-pulse": { name: "Anonymous employee pulse", category: "hr" },
  "wedding-rsvp": { name: "Wedding RSVP", category: "events" },
  "travel-signup": { name: "Group trip", category: "events" },
  "photo-booking": { name: "Photography session", category: "orders" },
  "flower-order": { name: "Bouquet order", category: "orders" },
  "restaurant-reservation": { name: "Table reservation", category: "orders" },
  "design-brief": { name: "Design brief", category: "operations" },
  "it-support": { name: "IT support", category: "operations" },
  "job-application": { name: "Job application", category: "hr" },
  "time-off": { name: "Time off request", category: "hr" },
  "volunteer-signup": { name: "Volunteer signup", category: "events" },
  "creative-workshop": { name: "Pottery workshop", category: "education" },
  "course-evaluation": { name: "Course evaluation", category: "education" },
  "beta-feedback": { name: "Product beta feedback", category: "feedback" },
  "sports-club": { name: "Tennis club signup", category: "education" },
  "cake-order": { name: "Custom cake order", category: "orders" },
} as const satisfies Record<string, Pick<FormTemplateDefinition, "name" | "category">>;

export function starter(id: keyof typeof formStarterTitles) {
  return { id, ...formStarterTitles[id] };
}
