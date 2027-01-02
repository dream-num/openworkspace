export default {
  "workspace.models.configure": "Configure a model connection in Admin › Apps › AI models first.",
  "workspace.retention.hold": 'Blocked by active legal hold "{name}": {reason}',
  "workspace.retention.indefinite": 'Blocked by retention rule "{name}": keep indefinitely.',
  "workspace.retention.unknownKeep":
    'Rule "{name}" blocks deletion because the resource age cannot be checked against the {days, number}-day minimum.',
  "workspace.retention.minimum": 'Rule "{name}" blocks deletion. Minimum retention in days: {days, number}.',
  "workspace.retention.unknownExpiry":
    'Rule "{name}" blocks deletion because the resource age cannot be checked against the {days, number}-day expiration period.',
  "workspace.retention.young":
    'Rule "{name}" blocks deletion because the {days, number}-day retention period has not ended.',
  "workspace.retention.expired": 'Rule "{name}" permits deletion after the {days, number}-day retention period.',
  "workspace.retention.clear": "No active legal hold or retention rule blocks policy deletion.",
  "workspace.refusal.privilege": "Only an administrator with the right permission can do this.",
  "workspace.refusal.privilegeDepartment":
    "Only an administrator of the organization, or of this department with the right permission, can do this.",
  "workspace.refusal.privilegeMember":
    "Only an administrator of the organization, or of this person’s department with the right permission, can do this.",
  "workspace.refusal.changed": "This has changed since you opened it. Load it again, then repeat your change.",
  "workspace.refusal.policy": "Your organization does not allow this. An administrator can change that.",
  "workspace.refusal.joinToken": "This join token no longer exists.",
  "workspace.refusal.machine": "This machine is no longer part of the cluster.",
};
