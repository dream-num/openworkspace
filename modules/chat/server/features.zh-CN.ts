// AI feature names and descriptions in Simplified Chinese.
import type { FeatureTranslation } from "@open-workspace/server-core/models";

export default {
  "chat.catchUp": {
    name: "聊天未读摘要",
    description: "在启用智能体摘要的聊天室中，按成员请求仅为其总结未读消息；总结时会将这些消息发送给对话模型。",
  },
  "chat.dictation": {
    name: "聊天语音输入",
    description: "使用语音模型将用户的语音转为消息文字；说话时音频会发送给模型。",
  },
  "chat.spaceAsync": {
    name: "聊天室智能体问卷与站会",
    description:
      "聊天室智能体会总结匿名问卷回复与每日站会进展；关闭后，投票与问卷仍可在无 AI 参与下正常使用；用量计入委任者的智能体。",
  },
  "chat.spaceSummaries": {
    name: "聊天室智能体摘要",
    description:
      "聊天室智能体会主动撰写每日或每周摘要以及已解决话题的结论，期间会将聊天室消息发送给对话模型；用量计入委任者的智能体。",
  },
  "chat.spaceTodos": {
    name: "聊天室智能体待办",
    description: "聊天室智能体会在消息中识别待办承诺，并向相关成员提议待确认的待办事项；用量计入委任者的智能体。",
  },
  "chat.voiceTranscripts": {
    name: "语音消息转写",
    description: "每条语音消息发送后，使用语音模型将其转写成文字，供成员阅读和搜索。",
  },
} satisfies Record<string, FeatureTranslation>;
