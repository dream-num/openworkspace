// AI feature names and descriptions in Simplified Chinese.
import type { FeatureTranslation } from "@open-workspace/server-core/models";

export default {
  "translation.chat": {
    name: "聊天翻译",
    description: "为读者翻译聊天消息时，会发送这些消息的文字内容。",
  },
  "translation.documents": {
    name: "文档翻译",
    description: "把用户要求翻译的文档、表格或演示文稿翻译成新文件，会发送其中的文字。",
  },
} satisfies Record<string, FeatureTranslation>;
