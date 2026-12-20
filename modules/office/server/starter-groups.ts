import type { StarterKind } from "@open-workspace/core/document-management";

// The server cannot import client manifests. scripts/messages.test.mjs checks every ID against those catalogs.
export const starterGroups: Record<StarterKind, Record<string, readonly string[]>> = {
  doc: {
    "reports": ["annualreport", "campaign", "progress", "friday", "forest", "operating", "finance"],
    "projects": ["ceramics", "consult", "decision"],
    "communications": ["inside", "casebook", "formal", "yearbook", "encore", "neighbours", "dispatch", "invitation"],
    "personal": ["credits", "graduatecv"],
  },
  smartdoc: {
    "team": ["teamroom", "oneonone", "handbook"],
    "projects": ["clientroom", "responsibility", "validate"],
    "education": ["bookshelf", "studyroom", "timetable"],
    "planning": ["weekplan", "focusday"],
    "creative": ["teatime", "palette", "storyboard", "folioindex", "outline"],
    "personal": ["petcare", "balance", "reflection", "intentions"],
  },
  sheet: {
    "sales": ["target", "ads", "funnel"],
    "finance": ["cashflow", "year", "profit", "aging", "event", "reconcile", "wallet"],
    "team": ["hiring", "meetings", "shifts", "pulse"],
    "inventory": ["stock", "reorder"],
    "projects": ["timeline", "matrix", "buildcost"],
    "planning": ["editorial"],
  },
  slide: {
    "reports": ["ridgeview", "courtyard", "fieldwork", "glow", "incident"],
    "creative": ["nightshift", "watergarden", "silverprint"],
    "business": ["boldstudio", "tailwind", "medialab", "introduce", "prototype"],
    "planning": ["swot", "sprout", "offsite", "evergreen"],
    "education": ["perspective", "plotline"],
    "personal": ["millinery"],
  },
  base: {
    "inventory": ["showroom", "negatives", "stacks"],
    "team": ["roster", "bookings"],
    "projects": ["meridian", "daylight", "triage"],
    "sales": ["indigo", "trading", "property"],
    "operations": ["switchboard", "nightwatch", "shelf", "storecheck", "workorders"],
    "content": ["newsroom", "soundstage"],
    "research": ["soundings", "feedback"],
  },
  board: {
    "reviews": ["sailboat", "blackbox", "festival", "fishbone"],
    "projects": ["climb", "radial", "quadrant", "outcomes", "delivery"],
    "research": ["interviews", "journey", "usecases"],
    "diagrams": ["relay", "branching", "branches"],
    "business": ["businessmodel"],
    "creative": ["moodboard", "wireframes", "monsters", "chapters"],
  },
  pdf: {
    "reports": ["uplands", "bluewater", "hirebrief", "quarterly"],
    "events": ["designweek", "postmark", "orchard", "milestones"],
    "creative": ["archive", "identity", "furnish", "imprint", "foresee"],
    "business": ["specimen", "ratecard", "nocturne", "farmfold"],
    "education": ["facilitate", "summer"],
    "planning": ["seasons"],
  },
  site: {
    "reports": ["growth", "revenue"],
    "business": ["studio", "advisor", "tower"],
    "portfolio": ["folio", "negative", "lightbox", "cinema", "projects", "mood", "crimson", "puppet"],
    "team": ["hub", "services", "citrus"],
    "personal": ["type"],
    "products": ["valley", "blueprint", "launch"],
  },
  form: {
    "events": ["event-registration", "wedding-rsvp", "travel-signup", "volunteer-signup"],
    "feedback": ["customer-feedback", "beta-feedback"],
    "operations": ["expense-request", "design-brief", "it-support"],
    "education": ["knowledge-quiz", "creative-workshop", "course-evaluation", "sports-club"],
    "hr": ["employee-pulse", "job-application", "time-off"],
    "orders": ["photo-booking", "flower-order", "restaurant-reservation", "cake-order"],
  },
};

export function defaultStarters(kind: StarterKind, category?: string): readonly string[] {
  const groups = starterGroups[kind];
  return category && Object.hasOwn(groups, category) ? groups[category] : [];
}
