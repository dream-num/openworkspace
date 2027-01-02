// Setting labels and descriptions in Simplified Chinese.
import type { SettingTranslation } from "@open-workspace/core/configuration";

export default {
  "files.publicLinks": {
    label: "允许文件公开链接",
    description: "允许文件管理者公开只读文件，访问者无需登录。关闭后，已有链接也无法访问。",
  },
  "files.publicLinkPassword": {
    label: "公开链接必须设置密码",
    description: "开启后，未设置密码的公开链接将无法访问，包括已有链接。",
  },
  "files.publicLinkDays": {
    label: "公开链接最长有效天数",
    description: "有效期超过此上限的链接将立即失效。",
  },
  "files.allowSharedDriveCreation": {
    label: "允许创建共享云端硬盘",
    description: "允许组织、部门或群组成员创建共享云端硬盘。现有共享云端硬盘将保留其成员和设置。",
  },
  "files.allowPersonalMoveToSharedDrive": {
    label: "允许将个人文件移入共享云端硬盘",
    description:
      "允许成员将“我的云端硬盘”中的文件和文件夹移入共享云端硬盘（所有权随之转移至共享云端硬盘）。关闭后仅允许复制，除非部门或群组单独允许。",
  },
  "files.sharedDriveMaxItems": {
    label: "单个共享云端硬盘最大项目数",
    description: "单个共享云端硬盘中可存放的文件与文件夹总数上限（默认 400,000）。",
  },
  "files.sharedDriveMaxDepth": {
    label: "共享云端硬盘最大文件夹嵌套层级",
    description: "共享云端硬盘内文件夹最多可嵌套的层级数（默认 20）。",
  },
  "files.sharedDriveMaxMembers": {
    label: "单个共享云端硬盘最大成员数",
    description: "单个共享云端硬盘中可添加的活跃成员数量上限（默认 600）。",
  },
  "files.maxUploadMegabytes": {
    label: "最大上传文件",
    description: "单个文件的上传上限，单位为 MB。默认 1024 MB，最低可设为 1 MB。组织上限不能超过部署上限。",
  },
  "files.maxPartMegabytes": {
    label: "文件附属部分大小上限",
    description:
      "文件在内容之外可包含的单张图片或其他附属部分的大小上限（单位：MB）。默认 50，即 Google 表格可插入的最大图片大小。组织上限可低于部署上限，但不能高于部署上限。",
  },
  "files.maxPartsPerFile": {
    label: "单个文件的附属部分数量上限",
    description:
      "单个文件在内容之外最多可包含的图片或其他附属部分数量。默认 15,000，即一个 Google 协作平台网站最多可包含的图片数。组织上限可低于部署上限，但不能高于部署上限。",
  },
  "files.newPartHours": {
    label: "释放空间时保留新图片的小时数",
    description:
      "清理文件空间时，在此小时数内加入且从未在内容中显示的图片或其他附属部分将予以保留（例如来自断开连接的浏览器、尚未完成写入的资源）。曾经显示过但现已移除的图片可立即释放。默认 24。",
  },
  "files.allowFileCreation": {
    label: "允许创建和上传文件",
    description: "允许组织或群组成员新建文档、电子表格、演示文稿、文件夹及上传文件。关闭后，已有文件仍可访问。",
  },
  "files.allowedCreationKinds": {
    label: "允许新建的文件类型",
    description:
      "允许成员新建或上传的文件类型列表：doc、smartdoc、sheet、slide、base、board、pdf、folder、upload。群组只能收紧组织的范围。",
  },
  "files.nearbyComputers": {
    label: "允许从附近的电脑获取文件",
    description:
      "允许桌面客户端从同一网络内同事的电脑获取已同步文件，而无需从服务器下载。需由用户在各自电脑上开启，每个文件均由服务器逐一授权给有下载权限的人，且传输全程加密。",
  },
} satisfies Record<string, SettingTranslation>;
