export default {
  "flows.missingStep": "{step} is not installed or not offered to flows here.",
  "flows.missingEvent": "The event {event} is not published here.",
  "flows.untitled": "Untitled flow",
  "flows.timeout": "The sign-in took too long; start it again.",
  "flows.restart": "The sign-in took too long or cannot be read; start it again in Settings › Connections.",
  "automation.review.announcement":
    "Post as {service} in {space} ({id}) to {count, plural, one {# current member} other {# current members}}?",
  "automation.notify.announcement": "Your organization’s announcement is waiting for your review",
  "automation.notify.review": "Your personal flow is waiting for your review",
  "automation.notify.answerKept": "{app} answered you privately",
  "automation.notify.answerKeptBody":
    "Someone in the conversation may not see this answer, so it is in the task's page.",
  "automation.datasync.schemadrift": "Flow paused due to schema drift",
  "automation.datasync.schemadriftBody":
    "{flow} was paused because the source schema changed. Review and confirm the new schema before resuming.",
  "automation.connector.poisoningDetected": "MCP tool flagged for prompt-injection risk ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Tool(s) {tools} on {connector} were held pending review because prompt-injection patterns were detected ({rules}).",
  "automation.connector.poisoningAcknowledged": "Flagged MCP tool approved with risk acknowledgment ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "An administrator acknowledged prompt-injection findings ({rules}) and allowed {tools} on {connector}.",
  "automation.breaker.openedTitle": "Outside connection circuit breaker opened ({connection})",
  "automation.breaker.openedBody":
    "{connection} tripped its circuit breaker after {failures, number} consecutive failures. Affected flow runs are held until recovery. Outside contact (manual only): {contact}.",
  "automation.breaker.openedNoContact":
    "{connection} tripped its circuit breaker after {failures, number} consecutive failures. Affected flow runs are held until recovery.",
  "automation.refusal.privateOnly":
    "Your organization lets flows and agents use only services on its own machines, and {name} is not one of them.",
  "automation.refusal.region": "Nothing was sent to {name}. {reason}",
  "automation.refusal.ownServers": "Your organization does not let people add or change MCP servers of their own.",
  "automation.refusal.webhooksDepartment": "Incoming webhooks are turned off for this department.",
  "automation.refusal.webhooksOrganization": "Incoming webhooks are turned off for your organization.",
  "automation.refusal.webhooksFix":
    "Ask an administrator to turn on incoming webhooks for your organization or department.",
  "automation.refusal.privateData":
    "Nothing was sent to {name}. Your organization keeps this data on its own servers: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {messages} documents {documents} recordings {recordings} typed {text people type to an assistant} files {files} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Your organization does not let personal connections write outside the workspace. Nothing was sent through “{name}”.",
  "automation.refusal.personalWriteApproval":
    "Sending data out of the workspace through “{name}” needs your approval each time.",
  "automation.refusal.personalWriteEnded":
    "Nothing was sent through “{name}”. The request to approve it was declined or is no longer open.",
  "automation.request.personalWrite.title": "Send data through “{name}”?",
  "automation.request.personalWrite.message":
    "Your personal connection “{name}” would send data out of the workspace, to {address}.",
};
