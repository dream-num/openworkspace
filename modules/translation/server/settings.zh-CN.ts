// Setting labels and descriptions in Simplified Chinese.
import type { SettingTranslation } from "@open-workspace/core/configuration";

export default {
  "translation.automatic": {
    label: "聊天自动翻译",
    description:
      "将以其他语言撰写的聊天消息翻译成每位读者的语言显示，原文一键可见。部署的值是各组织的默认值，组织的值是其成员的默认值；除非上一级已锁定，否则每个人都可以为自己开启或关闭。仅在有翻译服务提供聊天翻译时可用。",
  },
  "translation.automaticLock": {
    label: "自动翻译的锁定",
    description: "部署层面将聊天自动翻译锁定为默认值并应用于所有组织和个人的原因。留空则由组织和个人自行选择。",
  },
} satisfies Record<string, SettingTranslation>;
