import type { AppManifest } from "@open-workspace/client-core/apps";
import { registerResourceCardBody } from "@open-workspace/client-core/resource-card-slot";
import { CircleCheckBig, ListChecks } from "@open-workspace/client-core/ui/icons";
import { lazy } from "react";
import { CalendarPage } from "./calendar-page";
import { TaskCard } from "./ScheduleCard";

registerResourceCardBody("todos.item", TaskCard);

/**
 * Tasks: personal and shared to-dos, lists and filters at `#/tasks` (and `#/calendar/tasks` via the Calendar/Tasks
 * switch), served by the `todos` module.
 */
export const tasks: AppManifest = {
  id: "tasks",
  routeAliases: ["/calendar/tasks"],
  notificationFeed: { sources: [{ app: "todos" }], Actions: lazy(() => import("./TaskActions")) },
  name: "Tasks",
  messages: "calendar",
  service: "todos",
  color: "#3267da",
  icon: ListChecks,
  description: "Personal and shared to-dos, due dates and task lists.",
  startPage: true,
  widgets: { "todos.tasks": { View: lazy(() => import("./TasksWidget")), icon: CircleCheckBig } },
  Page: CalendarPage,
  resourceLinks: [
    {
      module: "todos",
      patterns: [
        "#/tasks/item/:task",
        "#/tasks?task=:task",
        "#/tasks/:task",
        "#/calendar/tasks/item/:task",
        "#/calendar/tasks?task=:task",
        "#/calendar/tasks/:task",
        "#/todos/:task",
      ],
      types: [["todos", "item"].join(".")],
      idParam: "task",
    },
  ],
};
