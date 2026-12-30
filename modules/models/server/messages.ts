export default {
  "models.learning.proposal.accept": "Accept",
  "models.learning.proposal.enable": "Accept and enable",
  "models.learning.proposal.decline": "Decline",
  "models.learning.proposal.weekly":
    "We suggest running every {weekday} at 09:00 ({zone}). You can change the time in your work proposals before enabling. 'Accept and enable' uses your chosen time. 'Accept' saves an inactive draft for later in Flows. 'Decline' creates no flow.",
  "models.learning.proposal.weeklyTime": "Every {weekday} at {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Save draft",
  "models.learning.proposal.enableWeekly": "Enable weekly",
  "models.learning.proposal.varying": "Hours vary. Save a draft now or choose a time before enabling.",
  "models.learning.proposal.manual":
    "Preview makes no changes. Each manual run can file one request and notify reviewers and copy recipients. People decide.\n{paths}",
  "models.learning.proposal.preview": "Preview",
  "models.learning.proposal.saved": "Open the saved flow",
  "models.learning.proposal.inactive": "Saved without activation. Check the steps and schedule in Flows.",
  "models.learning.proposal.active": "Flow enabled. Review its trigger and steps in Flows.",
  "models.learning.proposal.route": "Review approval paths learned from {count} requests",
  "models.learning.proposal.pair": "Choose a manual skill, a schedule, or both. Each choice needs your approval.",
  "models.connect.key": "The provider refused the key (401). Nothing was kept. Check the API key and try again.",
  "models.connect.denied": "The provider denied access (403). Nothing was kept. Check the key’s model permissions.",
  "models.connect.limit": "The provider is limiting requests (429). Nothing was kept. Try again later.",
  "models.connect.status":
    "The provider returned HTTP {status}. Nothing was kept. Check the API address and model access.",
  "models.connect.failed":
    "The model connection could not be verified. Nothing was kept. Check the API address and network, then try again.",
  "models.connect.noChat":
    "{provider} offered no chat model. Nothing was kept. Choose another provider or add the connection manually.",
  "models.connect.noAnswer":
    "{model} returned an empty reply. Nothing was kept. Try another provider or add the connection manually.",
  "models.feature.changed": "Recommendations changed. Review the available AI features again.",
  "models.member.denied": "Personal model access is unavailable. Check your organization’s policy or reopen settings.",
  "models.member.failed": "The personal model could not be verified or reached. Check the key and model.",
  "models.feature.off":
    "{name} is turned off for your organization. An administrator can turn it on in Admin › Apps › AI models and policies › Features.",
  "models.feature.withheld":
    "{name} is not offered by this deployment. Its administrators offer it by removing {id} from {setting}.",
  "models.feature.allOff": "Every use of {name} is turned off.",
  "models.feature.noModel":
    "No model that can serve {name} is chosen for it. An administrator chooses one in Admin › Apps › AI models and policies › Features.",
  "models.feature.queues":
    "This server does not run the queues (WORKSPACE_WORKER is off), and models are called from them.",
  "models.learning.erasure.notify.title": "Learning data erasure affects exported dataset releases",
  "models.learning.erasure.notify.body":
    "A contributor requested erasure of learning data included in {count, plural, one {# exported release} other {# exported releases}} ({releases}). Future releases exclude them; external trained models require retraining.",
  "models.release.guardrail.breach.title": "P0: AI release {release} automatically rolled back",
  "models.release.guardrail.breach.body":
    "A process or attention guardrail was breached and the department rollout was rolled back in one step. Check the AI release history for details.",
  "models.learning.proposal.flow.title": "You assemble {label} every {weekday}. Make it a flow?",
  "models.learning.proposal.flow.body":
    "Observed {count} consecutive {weekday}s running {label}. Review and accept in Your learning data to draft a scheduled Flow.",
  "models.provider.degraded.title": "AI model unavailable — degraded to rules-only mode",
  "models.provider.degraded.body":
    "Model providers for {use} are currently unavailable. Routine rules continue running without AI models.",
  "models.provider.limited.title": "AI model temporarily rate-limited",
  "models.provider.limited.body":
    "The models for {use} are under a provider rate limit (429). Try again later. Routine rules continue running without AI models.",
  "models.learning.proposal.flow.sunday": "Sunday",
  "models.learning.proposal.flow.monday": "Monday",
  "models.learning.proposal.flow.tuesday": "Tuesday",
  "models.learning.proposal.flow.wednesday": "Wednesday",
  "models.learning.proposal.flow.thursday": "Thursday",
  "models.learning.proposal.flow.friday": "Friday",
  "models.learning.proposal.flow.saturday": "Saturday",
  "models.refusal.choice": "You can no longer choose {model}. Pick another model.",
  "models.refusal.evaluateFirst": "Evaluate this model before you promote it.",
  "models.refusal.tidy": "Your organization does not tidy up dictated text for any voice input.",
  "models.learning.proposal.open": "Open your learning data",
  "models.learning.erasure.open": "Open learning data",
  "models.release.open": "Open AI releases",
  "models.provider.open": "Open AI connections",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {First-pass yield} overdueShare {Overdue share} discardRate {Discard rate} cardConfirmRate {Card confirm rate} escalationRate {P0 escalation rate} detailOpenRate {Detail open rate} badFeedbackRate {Bad feedback rate} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (limit {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Cycle time in minutes} costPerCase {Cost per case in USD} satisfaction {Satisfaction score} throughput {Cases per person and week} p0Alerts {P0 alerts per person and day} timeToDecision {Time to decision in minutes} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (limit {limit, number})",
  "models.refusal.replayBudget":
    "This replay would cost about {cost}, and {left} of this month’s replay budget is left. An administrator can raise the budget.",
};
