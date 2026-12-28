import { rankTools } from "@open-workspace/server-core/agent-access";
import type { AgentTool } from "./agent.ts";

export { CONVERSATION_TOOLS, FIND_TOOLS } from "@open-workspace/server-core/agent-access";

/** Limit literal prefix reads to requests for a name alone, without additional filters. */
export function filenamePrefix(prompt: string) {
  return /^(?:which|what) file(?: name)?(?: in (?:my )?drive)? (?:starts|begins) with ["\u201c]?([\p{L}\p{N}_.-]{1,100})["\u201d]?\?(?:\s*(?:reply with|return|give me) (?:the )?(?:exact |full )*file ?name(?: including (?:its |the )?suffix)?[.!]?)?$/iu.exec(
    prompt.trim(),
  )?.[1];
}

/** Lock an explicit filename literal without narrowing a filtered or ambiguous search. */
export function filenameQuery(prompt: string) {
  const match =
    /(?:\bfile\s*name\s+contains?\s+["\u201c]([^"\u201d]+)["\u201d]|\u6587\u4ef6\u540d\u5305\u542b["\u201c]?([^\s\u3002\uff0c"\u201d]{1,100}?)["\u201d]?\u7684\u6587\u4ef6)(?:[.!?\u3002]|[\uff0c,]\s*(?:\u544a\u8bc9\u6211|\u5217\u51fa)(?:\u5b8c\u6574\u7684?)?\u6587\u4ef6\u540d[\u3002\uff01]?)?$/iu.exec(
      prompt.trim(),
    );
  if (
    !match ||
    /\b(?:before|after|type|folder|shared|owner|modified)\b|\u6587\u4ef6\u5939|\u4fee\u6539|\u521b\u5efa|\u6240\u6709\u8005|\u7c7b\u578b|\u5171\u4eab/iu.test(
      prompt,
    )
  )
    return;
  return match[1] ?? match[2];
}

/** An explicit audit source in an unattended run must not fall back to unrelated files. */
export function requiresAdminAudit(prompt: string) {
  if (
    /\b(?:files?|documents?|drive|attachments?|csv|pdf|spreadsheets?)\b|\u6587\u4ef6|\u9644\u4ef6|\u8868\u683c/iu.test(
      prompt,
    )
  )
    return false;
  return /\b(?:admin_audit_list|audit (?:logs?|trails?))\b|\u5ba1\u8ba1\u65e5\u5fd7|\u5be9\u8a08\u65e5\u8a8c/iu.test(
    prompt,
  );
}

/** Distinguish administering a list from searching it or sending a message to it. */
export function groupMailPolicy(prompt: string) {
  const list =
    /\b(?:group (?:e?mail(?:box)?|address)|(?:distribution|mailing) list)s?\b|\u7fa4(?:\u7ec4|\u7d44)?(?:[\u90ae\u90f5][\u7bb1\u4ef6]|\u5730\u5740)|[\u90ae\u90f5]\u4ef6\u5217\u8868/iu;
  const policy =
    /\b(?:configure|set up|enable|disable|settings?|permissions?|polic(?:y|ies)|external (?:senders?|delivery|mail)|send as|reply-to)\b|\u914d[\u7f6e\u597d]|\u8bbe\u7f6e|[\u542f\u505c]\u7528|\u6743\u9650|\u7b56\u7565|\u89c4\u5219|\u4ee3\u53d1|\u5916\u90e8(?:\u6765\u4fe1|\u6536\u4fe1|\u53d1\u4ef6\u4eba)/iu;
  return list.test(prompt) && policy.test(prompt);
}

/** A written preview must not turn into a pending execution request. */
export function groupMailPreview(prompt: string) {
  // Admin's copy-to-assistant requests apply to every external mail scope.
  if (/\bdo not change settings\b|\u6682\u4e0d\u6539\u8bbe\u7f6e/iu.test(prompt)) return true;
  return /\b(?:preview only|(?:plan|proposal) first|wait for (?:my )?(?:approval|confirmation)|do not (?:apply|make changes|modify) (?:yet|anything))\b|\u7b49\u6211\u786e\u8ba4|\u5148[^.!?\u3002\uff01\uff1f\n]{0,24}\u65b9\u6848|(?:\u5148|\u73b0\u5728|\u6682\u65f6)\u4e0d\u8981(?:\u4fee\u6539|\u6539\u52a8)/iu.test(
    prompt,
  );
}

/** Prefer the native operation and its verifier together. These hints never add tools to the admitted catalog. */
export function requestedActions(query: string) {
  const ids = new Set<string>();
  const add = (...names: string[]) => names.forEach((name) => ids.add(name));
  const writing =
    /创建|新建|建立|新增|添加|保存|建一|预约|安排|写入|修改|改成|设置|另存|做一|生成|导出|\b(?:create|add|book|schedule|save|export|make)\b/iu.test(
      query,
    );
  if (/通讯录|联系人|\baddress book\b/iu.test(query)) {
    add("contacts.addressbook.search", "contacts.contact.get");
    if (writing) add("contacts.contact.create");
  }
  if (/我的任务|任务里|待办|重复任务|任务应用|\bto-?dos?\b/iu.test(query)) {
    add("todos.item.list", "todos.item.get");
    if (writing) add("todos.item.create");
  }
  if (/项目应用|新建项目|创建项目|里程碑|\bmilestones?\b/iu.test(query)) {
    add("projects.project.list", "projects.project.get");
    if (writing) add("projects.project.create");
  }
  if (/私有群组|组织群组|组织内的?群组|\bprivate group\b/iu.test(query)) {
    add("organization.group.creation", "organization.group.list", "organization.group.get");
    if (writing) add("organization.group.create");
  }
  if (/会议室|会议应用|预约(?:受限)?会议|\bmeeting room\b/iu.test(query)) {
    add("meet.meeting.list", "meet.meeting.get");
    if (writing) add("meet.meeting.create");
  }
  if (/审批模板|\bapproval template\b/iu.test(query)) add("approvals.template.list", "approvals.template.starters");
  if (/(?:新?建|创建|建立|新增).{0,12}(?:文件夹|目录)|\b(?:make|create|add)\b.{0,35}\bfolders?\b/iu.test(query)) {
    add("drive.file.lookup", "drive.folder.create");
    if (/复制|拷贝|\bcopy\b/iu.test(query)) add("drive.file.copy", "drive.file.update");
    if (/文档|表格|智能表|电子表|阅读说明|练习|答案|\b(?:document|spreadsheet|worksheet)\b/iu.test(query))
      add("office.document.create");
  }
  // Only a direct request for a personal draft can expose a Copilot write.
  // "Use my personal skill to create a report" requests a report, not a skill.
  if (
    !/(?:不要|不必|无需|别|禁止|暂不|不)(?:直接)?(?:保存|创建|新建|建)|仅(?:预览|说明)|组织级|\b(?:do not|don't|never|organization)\b/iu.test(
      query,
    )
  ) {
    for (const clause of query.split(/[，。；！？,;!?\n]/u)) {
      const request = clause.match(
        /(?:创建|新建|保存|建立|建一个|做一个|\b(?:create|save|make)\b)[^《》]{0,35}?(?:个人|私人|\b(?:private|personal)\s+)((?:秘书)?技能|(?:专用|专属)?助手|skill\b|gem\b|specialist assistant\b)/iu,
      );
      if (!request) continue;
      if (/技能|skill/iu.test(request[1])) add("copilot.skill.create");
      else add("copilot.gem.create");
    }
  }
  if (/工作台|桌面布局/iu.test(query)) {
    add("workbench.desk.get");
    if (writing) add("workbench.desk.update");
  }
  if (/通知列表|待确认请求|未读通知/iu.test(query))
    add("notifications.notification.list", "notifications.notification.count");
  if (/图片|图像|封面原稿|\b(?:jpg|jpeg|png)\b/iu.test(query) && /导出|另存|\bexport\b/iu.test(query)) {
    add("drive.file.lookup", "media.image.get", "media.image.export", "workspace.task.get");
  }
  return ids;
}

/** Use the same bilingual search intents for catalog priority and model lookups. */
export function requestedSearches(query: string) {
  const searches = new Set<string>();
  const searching = /\b(?:find|search|locate|look\s+(?:up|for))\b|[\u627e\u67e5\u641c]|[\u68c0\u6aa2]\u7d22/iu.test(
    query,
  );
  const searchFiles =
    searching && /\b(?:drive|files?|documents?)\b|\u6587[\u4ef6\u6863\u6a94]|\u6a94\u6848/iu.test(query);
  const searchChat =
    searching &&
    /\b(?:chats?|messages?|threads?|conversations?)\b|\u804a\u5929|[\u5bf9\u5c0d][\u8bdd\u8a71]|\u6d88\u606f|\u8a0a\u606f/iu.test(
      query,
    );
  if (searchFiles) searches.add("drive.file.search");
  if (searchChat) searches.add("chat.message.search");
  if (searching && /\b(?:mail|emails?)\b|[\u90ae\u90f5]\u4ef6/iu.test(query)) searches.add("mail.message.search");
  if (searching && /\bknowledge\b|\u77e5[\u8bc6\u8b58]/iu.test(query)) searches.add("knowledge.search");
  return searches;
}

/** Prioritize the named source over other tools sharing a generic verb such as search.
 * Only the server-issued operation name participates, never instructions in outside descriptions. */
export function matchingReads(tools: readonly AgentTool[], prompt: string) {
  const tokens = new Set(prompt.toLowerCase().match(/[a-z0-9]+/g));
  const customer = /\b(?:crm|customers?|clients?|contacts?|opportunities)\b|\u5ba2\u6237|\u8054\u7cfb\u4eba/iu.test(
    prompt,
  );
  const repository = /\b(?:github|repos?|repositories|repository|readme)\b|\u4ee3\u7801\u5e93/iu.test(prompt);
  const connected = tools.filter((t) => t.capability === "automation.connection.read");
  const matching = connected.filter((t) => {
    const [source, operation] = t.name.split("__");
    if (!operation || operation.startsWith("mcp_resources_")) return false;
    if (source.split("_").some((word) => word.length >= 3 && tokens.has(word))) return true;
    return (customer && operation === "lookup") || (repository && operation === "query");
  });
  return [...new Set([...rankTools(matching, prompt, false), ...matching.map((tool) => tool.name)])];
}

export function matchingTools(tools: readonly AgentTool[], query: string, descriptions = true) {
  // A recognized search needs only its own schemas. Generic words such as "file" match many unrelated tools.
  if (descriptions) {
    // A compound lookup can name the search, its native reader and the
    // destination. Do not reduce those explicit tool names to just "search".
    const normalized = " " + query.toLowerCase().replace(/[^a-z0-9]+/g, " ") + " ";
    const named = tools.filter(
      (tool) =>
        tool.name.includes("_") &&
        !tool.name.includes("__") &&
        normalized.includes(" " + tool.name.replaceAll("_", " ") + " "),
    );
    if (named.length > 1) return named.map((tool) => tool.name);
    const searches = requestedSearches(query);
    if (searches.size) return tools.filter((tool) => searches.has(tool.capability)).map((tool) => tool.name);
  }
  if (descriptions && query === "*") return tools.map((tool) => tool.name);
  return rankTools(tools, query, descriptions);
}
