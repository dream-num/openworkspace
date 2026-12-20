import type { FeatureTranslation } from "@open-workspace/server-core/models";

export default {
  "approvals.drafts": {
    name: "用文字编排审批流程",
    description: "根据用户需求、模板名称、字段和审批规则拟定修改建议，由维护者审阅后发布。",
    off: "组织尚未启用审批流程编排。请联系管理员在 AI 模型与策略中启用。",
  },
} satisfies Record<string, FeatureTranslation>;
