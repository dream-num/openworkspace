import type {
  CopilotRepository,
  StoredActivity,
  StoredDailyBriefing,
  StoredFailure,
  StoredGem,
  StoredDeviceMessage,
  StoredInboxItem,
  StoredNotice,
  StoredResearchReport,
  StoredSkill,
  StoredWork,
} from "@open-workspace/copilot-server/repository";
import { WorkspaceError } from "@open-workspace/core/errors";
import {
  activityValues,
  agentColumns,
  agentRow,
  agentValues,
  bodyOf,
  dailyBriefingValues,
  deviceBody,
  deviceRow,
  deviceTaskBody,
  deviceTaskRow,
  failureValues,
  gemValues,
  inboxValues,
  noteRow,
  placeMemoryColumns,
  placeMemoryRow,
  placeMemoryValues,
  researchReportValues,
  runColumns,
  runRow,
  runValues,
  sessionRow,
  sessionValues,
  skillStateRow,
  skillValues,
  workValues,
} from "../schema/copilot.ts";
import type {
  AgentRow,
  BodyRow,
  DeviceRow,
  DeviceTaskRow,
  NoteRow,
  PlaceMemoryRow,
  RunRow,
  SessionRow,
  SkillStateRow,
} from "../schema/copilot.ts";
import { repositoryOf } from "./database.ts";
import type { SqliteDatabase } from "./database.ts";

export function sqliteCopilot(database: SqliteDatabase): CopilotRepository {
  const sql = (text: string) => database.prepare(text);
  const putSession =
    sql(`INSERT INTO copilot_sessions (workspace_id, id, user_id, title, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, id) DO UPDATE SET title = excluded.title, updated_at = excluded.updated_at WHERE copilot_sessions.user_id = excluded.user_id`);
  const session = sql("SELECT * FROM copilot_sessions WHERE workspace_id = ? AND id = ?");
  const sessions = sql(
    "SELECT * FROM copilot_sessions WHERE workspace_id = ? AND user_id = ? ORDER BY updated_at DESC, id DESC LIMIT ?",
  );
  const removeSession = sql("DELETE FROM copilot_sessions WHERE workspace_id = ? AND id = ? AND user_id = ?");
  const putRun =
    sql(`INSERT INTO copilot_runs (${runColumns}) SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?
    FROM copilot_sessions WHERE workspace_id = ? AND id = ? AND user_id = ?
    ON CONFLICT (workspace_id, id) DO UPDATE SET state = excluded.state, prompt = excluded.prompt, answer = excluded.answer, target = excluded.target,
      context = excluded.context, profile_version = excluded.profile_version, provider = excluded.provider, use_id = excluded.use_id, started_at = excluded.started_at,
      ended_at = excluded.ended_at, error = excluded.error, steps = excluded.steps, artifacts = excluded.artifacts, input = excluded.input, skills = excluded.skills, run_time = excluded.run_time
        WHERE copilot_runs.user_id = excluded.user_id AND copilot_runs.session_id = excluded.session_id`);
  const run = sql(
    "SELECT r.* FROM copilot_runs r JOIN copilot_sessions s ON s.workspace_id = r.workspace_id AND s.id = r.session_id AND s.user_id = r.user_id WHERE r.workspace_id = ? AND r.id = ?",
  );
  const runs = sql(
    "SELECT r.* FROM copilot_runs r JOIN copilot_sessions s ON s.workspace_id = r.workspace_id AND s.id = r.session_id AND s.user_id = r.user_id WHERE r.workspace_id = ? AND r.session_id = ? AND r.user_id = ? ORDER BY r.started_at, r.id",
  );
  const answeredBy = sql(
    "SELECT r.* FROM copilot_runs r JOIN copilot_sessions s ON s.workspace_id = r.workspace_id AND s.id = r.session_id AND s.user_id = r.user_id WHERE r.workspace_id = ? AND r.user_id = ? AND r.provider = ? ORDER BY r.started_at DESC, r.id DESC LIMIT ?",
  );
  const unfinished = sql(
    "SELECT r.* FROM copilot_runs r JOIN copilot_sessions s ON s.workspace_id = r.workspace_id AND s.id = r.session_id AND s.user_id = r.user_id WHERE r.state IN ('running', 'waiting')",
  );
  const old = sql("DELETE FROM copilot_sessions WHERE workspace_id = ? AND updated_at < ?");
  const agent = sql("SELECT * FROM copilot_agents WHERE workspace_id = ? AND person_id = ?");
  const agents = sql("SELECT * FROM copilot_agents WHERE workspace_id = ? ORDER BY created_at, id");
  const addAgent = sql(
    `INSERT INTO copilot_agents (${agentColumns}) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING`,
  );
  const changeAgent = sql(
    "UPDATE copilot_agents SET name = ?, persona = ?, face = ?, version = ?, updated_at = ? WHERE workspace_id = ? AND person_id = ? AND id = ? AND version = ?",
  );
  const notes = sql(
    "SELECT * FROM copilot_agent_notes WHERE workspace_id = ? AND person_id = ? ORDER BY updated_at DESC, id DESC",
  );
  const addNotice = sql(
    "INSERT INTO copilot_thread_notices (workspace_id, session_id, id, at, body) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
  );
  const changeNotice = sql(
    "UPDATE copilot_thread_notices SET body = ? WHERE workspace_id = ? AND session_id = ? AND id = ? AND body = ?",
  );
  const notices = sql(
    "SELECT body FROM copilot_thread_notices WHERE workspace_id = ? AND session_id = ? ORDER BY at DESC, id DESC LIMIT ?",
  );
  const notice = sql("SELECT body FROM copilot_thread_notices WHERE workspace_id = ? AND session_id = ? AND id = ?");
  const putNote =
    sql(`INSERT INTO copilot_agent_notes (workspace_id, id, person_id, text, followed, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, id) DO UPDATE SET text = excluded.text, followed = excluded.followed, updated_at = excluded.updated_at WHERE copilot_agent_notes.person_id = excluded.person_id`);
  const removeNote = sql("DELETE FROM copilot_agent_notes WHERE workspace_id = ? AND person_id = ? AND id = ?");
  const removeNotes = sql("DELETE FROM copilot_agent_notes WHERE workspace_id = ? AND person_id = ?");
  const listPlaceMemories = sql(`SELECT * FROM copilot_place_memories
    WHERE workspace_id = ? AND place_kind = ? AND place_id = ?
      AND (? IS NULL OR category = ?)
      AND (? = 1 OR archived_at IS NULL)
      AND (? IS NULL OR expires_at IS NULL OR expires_at > ?)
    ORDER BY updated_at DESC, id DESC`);
  const getPlaceMemory = sql(
    "SELECT * FROM copilot_place_memories WHERE workspace_id = ? AND place_kind = ? AND place_id = ? AND id = ?",
  );
  const addPlaceMemory = sql(
    `INSERT INTO copilot_place_memories (${placeMemoryColumns}) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING`,
  );
  const changePlaceMemory = sql(`UPDATE copilot_place_memories
    SET category = ?, text = ?, provenance = ?, version = ?, updated_at = ?, expires_at = ?, archived_at = ?
    WHERE workspace_id = ? AND place_kind = ? AND place_id = ? AND id = ? AND version = ?`);
  const removePlaceMemory = sql(
    "DELETE FROM copilot_place_memories WHERE workspace_id = ? AND place_kind = ? AND place_id = ? AND id = ?",
  );
  const clearPlaceMemoriesAll = sql(
    "DELETE FROM copilot_place_memories WHERE workspace_id = ? AND place_kind = ? AND place_id = ?",
  );
  const clearPlaceMemoriesByCat = sql(
    "DELETE FROM copilot_place_memories WHERE workspace_id = ? AND place_kind = ? AND place_id = ? AND category = ?",
  );
  const devices = sql(
    "SELECT seen_at, body FROM copilot_devices WHERE workspace_id = ? AND person_id = ? ORDER BY created_at, id",
  );
  const everyDevice = sql("SELECT seen_at, body FROM copilot_devices WHERE workspace_id = ? ORDER BY created_at, id");
  const device = sql("SELECT seen_at, body FROM copilot_devices WHERE workspace_id = ? AND id = ?");
  const addDevice = sql(
    "INSERT INTO copilot_devices (workspace_id, id, person_id, revision, created_at, seen_at, body) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
  );
  const changeDevice = sql(
    "UPDATE copilot_devices SET revision = ?, body = ? WHERE workspace_id = ? AND id = ? AND person_id = ? AND revision = ?",
  );
  const seeDevice = sql("UPDATE copilot_devices SET seen_at = ? WHERE workspace_id = ? AND id = ?");
  const removeDevice = sql("DELETE FROM copilot_devices WHERE workspace_id = ? AND id = ? AND person_id = ?");
  const addDeviceTask = sql(
    "INSERT INTO copilot_device_tasks (workspace_id, id, device_id, state, attempt, created_at, contact_at, ended_at, body) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
  );
  const deviceTask = sql("SELECT contact_at, body FROM copilot_device_tasks WHERE workspace_id = ? AND id = ?");
  const waitingDeviceTasks = sql(
    "SELECT contact_at, body FROM copilot_device_tasks WHERE workspace_id = ? AND device_id = ? AND state = 'waiting' ORDER BY created_at, id",
  );
  const recentDeviceTasks = sql(
    "SELECT contact_at, body FROM copilot_device_tasks WHERE workspace_id = ? AND device_id = ? ORDER BY created_at DESC, id DESC LIMIT ?",
  );
  const changeDeviceTask = sql(
    "UPDATE copilot_device_tasks SET state = ?, attempt = ?, contact_at = ?, ended_at = ?, body = ? WHERE workspace_id = ? AND id = ? AND state = ? AND attempt IS ?",
  );
  const touchDeviceTask = sql("UPDATE copilot_device_tasks SET contact_at = ? WHERE workspace_id = ? AND id = ?");
  const addDeviceMessage = sql(`INSERT INTO copilot_device_messages (workspace_id, task_id, side, seq, body)
    SELECT ?, ?, ?, ?, ? FROM copilot_device_tasks WHERE workspace_id = ? AND id = ? ON CONFLICT DO NOTHING`);
  const deviceMessages = sql(
    "SELECT seq, body FROM copilot_device_messages WHERE workspace_id = ? AND task_id = ? AND side = ? AND seq > ? ORDER BY seq LIMIT ?",
  );
  const removeDeviceMessages = sql("DELETE FROM copilot_device_messages WHERE workspace_id = ? AND task_id = ?");
  const purgeDeviceTasks = sql(
    "DELETE FROM copilot_device_tasks WHERE workspace_id = ? AND COALESCE(ended_at, contact_at) < ?",
  );
  const purgePlaceMemoriesAll = sql(
    "DELETE FROM copilot_place_memories WHERE workspace_id = ? AND place_kind = ? AND place_id = ?",
  );
  const purgePlaceMemoriesFiltered = sql(`DELETE FROM copilot_place_memories
    WHERE workspace_id = ? AND place_kind = ?
      AND (? IS NULL OR place_id = ?)
      AND ((? IS NOT NULL AND updated_at < ?) OR (? IS NOT NULL AND expires_at IS NOT NULL AND expires_at <= ?))`);
  const work = sql("SELECT body FROM copilot_agent_work WHERE workspace_id = ? AND person_id = ?");
  const addWork = sql(
    "INSERT INTO copilot_agent_work (workspace_id, person_id, next_wake, version, body) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
  );
  const changeWork = sql(
    "UPDATE copilot_agent_work SET next_wake = ?, version = ?, body = ? WHERE workspace_id = ? AND person_id = ? AND version = ?",
  );
  const unplanned =
    sql(`SELECT a.workspace_id, a.person_id FROM copilot_agents a LEFT JOIN copilot_agent_work w ON w.workspace_id = a.workspace_id AND w.person_id = a.person_id
    WHERE w.next_wake IS NULL OR w.next_wake < ? ORDER BY a.created_at, a.id LIMIT ?`);
  const addInbox = sql(
    "INSERT INTO copilot_agent_inbox (workspace_id, person_id, id, at, body) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
  );
  const inbox = sql(
    "SELECT body FROM copilot_agent_inbox WHERE workspace_id = ? AND person_id = ? ORDER BY at, id LIMIT ?",
  );
  const takeInbox = sql("DELETE FROM copilot_agent_inbox WHERE workspace_id = ? AND person_id = ? AND id = ?");
  const addActivity = sql(
    "INSERT INTO copilot_activity (workspace_id, id, person_id, at, undone_at, body) VALUES (?, ?, ?, ?, ?, ?)",
  );
  const activity = sql("SELECT body FROM copilot_activity WHERE workspace_id = ? AND id = ?");
  const activities = sql(
    "SELECT body FROM copilot_activity WHERE workspace_id = ? AND person_id = ? AND (? IS NULL OR at < ?) ORDER BY at DESC, id DESC LIMIT ?",
  );
  const undone = sql(
    "UPDATE copilot_activity SET undone_at = ?, body = ? WHERE workspace_id = ? AND id = ? AND person_id = ? AND undone_at IS NULL",
  );
  const failure = sql("SELECT body FROM copilot_failures WHERE workspace_id = ? AND person_id = ? AND key = ?");
  const putFailure =
    sql(`INSERT INTO copilot_failures (workspace_id, person_id, key, last_at, resolved_at, body) VALUES (?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, person_id, key) DO UPDATE SET last_at = excluded.last_at, resolved_at = excluded.resolved_at, body = excluded.body`);
  const failures = sql(
    "SELECT body FROM copilot_failures WHERE workspace_id = ? AND person_id = ? AND resolved_at IS NULL ORDER BY last_at DESC, key DESC",
  );
  const skill = sql("SELECT body FROM copilot_skills WHERE workspace_id = ? AND id = ?");
  const skills = sql(
    "SELECT body FROM copilot_skills WHERE workspace_id = ? AND (? IS NULL OR scope = ?) ORDER BY created_at, id",
  );
  const putSkill =
    sql(`INSERT INTO copilot_skills (workspace_id, id, scope, owner_id, created_at, updated_at, body) VALUES (?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, id) DO UPDATE SET scope = excluded.scope, owner_id = excluded.owner_id, updated_at = excluded.updated_at, body = excluded.body`);
  const removeSkill = sql("DELETE FROM copilot_skills WHERE workspace_id = ? AND id = ?");
  const removeSkillStates = sql("DELETE FROM copilot_skill_states WHERE workspace_id = ? AND skill_id = ?");
  const skillStates = sql(
    "SELECT * FROM copilot_skill_states WHERE workspace_id = ? AND person_id = ? ORDER BY skill_id",
  );
  const putSkillState =
    sql(`INSERT INTO copilot_skill_states (workspace_id, person_id, skill_id, state, at) VALUES (?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, person_id, skill_id) DO UPDATE SET state = excluded.state, at = excluded.at`);
  const gem = sql("SELECT body FROM copilot_gems WHERE workspace_id = ? AND id = ?");
  const gems = sql(
    "SELECT body FROM copilot_gems WHERE workspace_id = ? AND (? IS NULL OR scope = ?) ORDER BY updated_at DESC, id",
  );
  const putGem =
    sql(`INSERT INTO copilot_gems (workspace_id, id, scope, owner_id, created_at, updated_at, body) VALUES (?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, id) DO UPDATE SET scope = excluded.scope, owner_id = excluded.owner_id, updated_at = excluded.updated_at, body = excluded.body`);
  const removeGem = sql("DELETE FROM copilot_gems WHERE workspace_id = ? AND id = ?");
  const researchReport = sql("SELECT body FROM copilot_research_reports WHERE workspace_id = ? AND id = ?");
  const researchReports = sql(
    "SELECT body FROM copilot_research_reports WHERE workspace_id = ? AND user_id = ? ORDER BY created_at DESC, id DESC LIMIT ?",
  );
  const putResearchReport =
    sql(`INSERT INTO copilot_research_reports (workspace_id, id, user_id, created_at, updated_at, body) VALUES (?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, id) DO UPDATE SET updated_at = excluded.updated_at, body = excluded.body`);
  const dailyBriefing = sql(
    "SELECT body FROM copilot_daily_briefings WHERE workspace_id = ? AND user_id = ? AND day = ? ORDER BY created_at DESC, id DESC LIMIT 1",
  );
  const dailyBriefings = sql(
    "SELECT body FROM copilot_daily_briefings WHERE workspace_id = ? AND user_id = ? ORDER BY created_at DESC, id DESC LIMIT ?",
  );
  const putDailyBriefing =
    sql(`INSERT INTO copilot_daily_briefings (workspace_id, id, user_id, day, created_at, body) VALUES (?, ?, ?, ?, ?, ?)
    ON CONFLICT (workspace_id, id) DO UPDATE SET day = excluded.day, body = excluded.body`);
  const one = <T>(row: unknown) => (row ? bodyOf<T>(row as BodyRow) : undefined);
  const all = <T>(rows: unknown[]) => (rows as BodyRow[]).map((row) => bodyOf<T>(row));
  return repositoryOf<CopilotRepository>(database, {
    putSession(entry) {
      if (!putSession.run(...sessionValues(entry)).changes)
        throw new WorkspaceError("not_found", "There is no such conversation of yours.");
    },
    changeNotice: (workspace, session, previous, entry) =>
      changeNotice.run(JSON.stringify(entry), workspace, session, previous.id, JSON.stringify(previous)).changes > 0,
    addNotice: (workspace, session, entry) =>
      addNotice.run(workspace, session, entry.id, entry.at, JSON.stringify(entry)).changes > 0,
    notices: (workspace, session, limit) => all<StoredNotice>(notices.all(workspace, session, limit)),
    notice: (workspace, session, id) => {
      const row = notice.get(workspace, session, id) as BodyRow | undefined;
      return row && bodyOf<StoredNotice>(row);
    },
    session: (workspace, id) => {
      const row = session.get(workspace, id) as SessionRow | undefined;
      return row && sessionRow(row);
    },
    sessions: (workspace, user, limit) => (sessions.all(workspace, user, limit) as SessionRow[]).map(sessionRow),
    removeSession: (workspace, id, user) => removeSession.run(workspace, id, user).changes > 0,
    putRun(entry) {
      const result = putRun.run(...runValues(entry), entry.workspace, entry.session, entry.user);
      if (!result.changes) throw new WorkspaceError("not_found", "There is no such conversation of yours.");
    },
    run: (workspace, id) => {
      const row = run.get(workspace, id) as RunRow | undefined;
      return row && runRow(row);
    },
    runs: (workspace, session, user) => (runs.all(workspace, session, user) as RunRow[]).map(runRow),
    answeredBy: (workspace, user, provider, limit) =>
      (answeredBy.all(workspace, user, provider, limit) as RunRow[]).map(runRow),
    unfinished: () => (unfinished.all() as RunRow[]).map(runRow),
    purge: (workspace, before) => Number(old.run(workspace, before).changes),
    agent: (workspace, person) => {
      const row = agent.get(workspace, person) as AgentRow | undefined;
      return row && agentRow(row);
    },
    agents: (workspace) => (agents.all(workspace) as AgentRow[]).map(agentRow),
    putAgent: (entry, expectedVersion) =>
      expectedVersion === 0
        ? addAgent.run(...agentValues(entry)).changes > 0
        : changeAgent.run(
            entry.name,
            entry.persona,
            JSON.stringify(entry.face),
            entry.version,
            entry.updatedAt,
            entry.workspace,
            entry.person,
            entry.id,
            expectedVersion,
          ).changes > 0,
    notes: (workspace, person) => (notes.all(workspace, person) as NoteRow[]).map(noteRow),
    putNote: (entry) =>
      putNote.run(
        entry.workspace,
        entry.id,
        entry.person,
        entry.text,
        entry.followed ? 1 : 0,
        entry.createdAt,
        entry.updatedAt,
      ).changes > 0,
    removeNotes: (workspace, person, id) =>
      Number((id === undefined ? removeNotes.run(workspace, person) : removeNote.run(workspace, person, id)).changes),
    placeMemories: (workspace, placeKind, placeId, options = {}) =>
      (
        listPlaceMemories.all(
          workspace,
          placeKind,
          placeId,
          options.category ?? null,
          options.category ?? null,
          options.includeArchived ? 1 : 0,
          options.now ?? null,
          options.now ?? null,
        ) as PlaceMemoryRow[]
      ).map(placeMemoryRow),
    placeMemory: (workspace, placeKind, placeId, id) => {
      const row = getPlaceMemory.get(workspace, placeKind, placeId, id) as PlaceMemoryRow | undefined;
      return row && placeMemoryRow(row);
    },
    putPlaceMemory: (entry, expectedVersion) =>
      expectedVersion === undefined || expectedVersion === 0
        ? addPlaceMemory.run(...placeMemoryValues(entry)).changes > 0
        : changePlaceMemory.run(
            entry.category,
            entry.text,
            JSON.stringify(entry.provenance),
            entry.version,
            entry.updatedAt,
            entry.expiresAt ?? null,
            entry.archivedAt ?? null,
            entry.workspace,
            entry.placeKind,
            entry.placeId,
            entry.id,
            expectedVersion,
          ).changes > 0,
    removePlaceMemory: (workspace, placeKind, placeId, id) =>
      removePlaceMemory.run(workspace, placeKind, placeId, id).changes > 0,
    clearPlaceMemories: (workspace, placeKind, placeId, category) =>
      Number(
        (category === undefined
          ? clearPlaceMemoriesAll.run(workspace, placeKind, placeId)
          : clearPlaceMemoriesByCat.run(workspace, placeKind, placeId, category)
        ).changes,
      ),
    purgePlaceMemories: (workspace, placeKind, options = {}) => {
      if (options.before === undefined && options.now === undefined) {
        if (options.placeId === undefined) return 0;
        return Number(purgePlaceMemoriesAll.run(workspace, placeKind, options.placeId).changes);
      }
      return Number(
        purgePlaceMemoriesFiltered.run(
          workspace,
          placeKind,
          options.placeId ?? null,
          options.placeId ?? null,
          options.before ?? null,
          options.before ?? null,
          options.now ?? null,
          options.now ?? null,
        ).changes,
      );
    },
    work: (workspace, person) => one<StoredWork>(work.get(workspace, person)),
    putWork: (entry, expectedVersion) =>
      expectedVersion === 0
        ? addWork.run(...workValues(entry)).changes > 0
        : changeWork.run(
            entry.nextWake ?? null,
            entry.version,
            JSON.stringify(entry),
            entry.workspace,
            entry.person,
            expectedVersion,
          ).changes > 0,
    unplanned: (before, limit) =>
      (unplanned.all(before, limit) as { workspace_id: string; person_id: string }[]).map((row) => ({
        workspace: row.workspace_id,
        person: row.person_id,
      })),
    addInbox: (entry) => addInbox.run(...inboxValues(entry)).changes > 0,
    inbox: (workspace, person, limit) => all<StoredInboxItem>(inbox.all(workspace, person, limit)),
    takeInbox: (workspace, person, ids) =>
      ids.reduce((taken, id) => taken + Number(takeInbox.run(workspace, person, id).changes), 0),
    addActivity(entry) {
      addActivity.run(...activityValues(entry));
    },
    activity: (workspace, id) => one<StoredActivity>(activity.get(workspace, id)),
    activities: (workspace, person, filter) =>
      all<StoredActivity>(
        activities.all(workspace, person, filter.before ?? null, filter.before ?? null, filter.limit),
      ),
    markUndone(workspace, person, id, at, by) {
      const found = one<StoredActivity>(activity.get(workspace, id));
      if (!found || found.person !== person) return false;
      return (
        undone.run(at, JSON.stringify({ ...found, undoneAt: at, undoneBy: by }), workspace, id, person).changes > 0
      );
    },
    failure: (workspace, person, key) => one<StoredFailure>(failure.get(workspace, person, key)),
    putFailure(entry) {
      putFailure.run(...failureValues(entry));
    },
    failures: (workspace, person) => all<StoredFailure>(failures.all(workspace, person)),
    skill: (workspace, id) => one<StoredSkill>(skill.get(workspace, id)),
    skills: (workspace, scope) => all<StoredSkill>(skills.all(workspace, scope ?? null, scope ?? null)),
    putSkill(entry) {
      putSkill.run(...skillValues(entry));
    },
    removeSkill(workspace, id) {
      removeSkillStates.run(workspace, id);
      return removeSkill.run(workspace, id).changes > 0;
    },
    skillStates: (workspace, person) => (skillStates.all(workspace, person) as SkillStateRow[]).map(skillStateRow),
    putSkillState(entry) {
      putSkillState.run(entry.workspace, entry.person, entry.skill, entry.state, entry.at);
    },
    gem: (workspace, id) => one<StoredGem>(gem.get(workspace, id)),
    gems: (workspace, scope) => all<StoredGem>(gems.all(workspace, scope ?? null, scope ?? null)),
    putGem(entry) {
      putGem.run(...gemValues(entry));
    },
    removeGem: (workspace, id) => removeGem.run(workspace, id).changes > 0,
    researchReport: (workspace, id) => one<StoredResearchReport>(researchReport.get(workspace, id)),
    researchReports: (workspace, userId, limit) =>
      all<StoredResearchReport>(researchReports.all(workspace, userId, limit)),
    putResearchReport(entry) {
      putResearchReport.run(...researchReportValues(entry));
    },
    dailyBriefing: (workspace, userId, day) => one<StoredDailyBriefing>(dailyBriefing.get(workspace, userId, day)),
    dailyBriefings: (workspace, userId, limit) =>
      all<StoredDailyBriefing>(dailyBriefings.all(workspace, userId, limit)),
    putDailyBriefing(entry) {
      putDailyBriefing.run(...dailyBriefingValues(entry));
    },
    devices: (workspace, person) =>
      (
        (person === undefined ? everyDevice.all(workspace) : devices.all(workspace, person)) as unknown as DeviceRow[]
      ).map(deviceRow),
    device: (workspace, id) => {
      const row = device.get(workspace, id) as DeviceRow | undefined;
      return row && deviceRow(row);
    },
    putDevice: (entry, expectedRevision) =>
      expectedRevision === 0
        ? addDevice.run(
            entry.workspace,
            entry.id,
            entry.person,
            entry.revision,
            entry.createdAt,
            entry.seenAt ?? null,
            deviceBody(entry),
          ).changes > 0
        : changeDevice.run(entry.revision, deviceBody(entry), entry.workspace, entry.id, entry.person, expectedRevision)
            .changes > 0,
    seeDevice(workspace, id, at) {
      seeDevice.run(at ?? null, workspace, id);
    },
    removeDevice: (workspace, person, id) => removeDevice.run(workspace, id, person).changes > 0,
    addDeviceTask(entry) {
      addDeviceTask.run(
        entry.workspace,
        entry.id,
        entry.device,
        entry.state,
        entry.attempt ?? null,
        entry.createdAt,
        entry.contactAt,
        entry.endedAt ?? null,
        deviceTaskBody(entry),
      );
    },
    deviceTask: (workspace, id) => {
      const row = deviceTask.get(workspace, id) as DeviceTaskRow | undefined;
      return row && deviceTaskRow(row);
    },
    waitingDeviceTasks: (workspace, id) =>
      (waitingDeviceTasks.all(workspace, id) as unknown as DeviceTaskRow[]).map(deviceTaskRow),
    recentDeviceTasks: (workspace, id, limit) =>
      (recentDeviceTasks.all(workspace, id, limit) as unknown as DeviceTaskRow[]).map(deviceTaskRow),
    changeDeviceTask: (entry, from, attempt) =>
      changeDeviceTask.run(
        entry.state,
        entry.attempt ?? null,
        entry.contactAt,
        entry.endedAt ?? null,
        deviceTaskBody(entry),
        entry.workspace,
        entry.id,
        from,
        attempt ?? null,
      ).changes > 0,
    touchDeviceTask(workspace, id, at) {
      touchDeviceTask.run(at, workspace, id);
    },
    addDeviceMessages(workspace, task, side, messages) {
      for (const { seq, message } of messages)
        addDeviceMessage.run(workspace, task, side, seq, JSON.stringify(message), workspace, task);
    },
    deviceMessages: (workspace, task, side, after, limit) =>
      (deviceMessages.all(workspace, task, side, after, limit) as unknown as { seq: number; body: string }[]).map(
        (row): StoredDeviceMessage => ({ seq: row.seq, message: JSON.parse(row.body) }),
      ),
    removeDeviceMessages(workspace, task) {
      removeDeviceMessages.run(workspace, task);
    },
    purgeDeviceTasks: (workspace, before) => Number(purgeDeviceTasks.run(workspace, before).changes),
  });
}
