// Setting labels and descriptions in Simplified Chinese.
import type { SettingTranslation } from "@open-workspace/core/configuration";

export default {
  "nextcloud.address": {
    label: "Nextcloud 地址",
    description:
      "组织的 Nextcloud 访问地址，例如 https://cloud.example.com。成员可在其中连接各自的账号，并将其中的文件以只读方式挂载到云端硬盘。如果 Nextcloud 位于专用网络，还需设置 WORKSPACE_WEBHOOKS_PRIVATE_ADDRESSES。",
  },
} satisfies Record<string, SettingTranslation>;
