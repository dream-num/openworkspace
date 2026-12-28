# 0149 Project fields and task identity

Date: 2026-12-27. Status: proposed.

## Context

An employee can receive work in a Chat space, schedule it in Calendar and complete it in Tasks. A manager can link the task to more than one project. The projects may use different stages and different review criteria. Each reader may have different access to the original conversation, tasks and files.

## Decision

Keep one task ID. Todos owns acceptance, assignment, dates and completion. Projects owns each project's typed fields, stages, row order and shared views. The page uses ordinary DOM controls and the registered Calendar surface. The work model is a portable contract usable by another client. Private views are keyed by workspace, member and project. The home scope contains personal collections and followed references. None of those records grants access to its sources.

We considered storing another task in each project and synchronizing changes. That would require conflict resolution between owners and could leave a readable copy after access was revoked. Making a Smart Table a prerequisite would also add a document lifecycle and a second sharing decision to everyday task management. Neither is required to support project views.

## Consequences

The same task can be in review in one project and ready for release in another. Completing it updates both. The optional payload uses the existing versioned plan on SQLite and PostgreSQL. A project edit can conflict with another plan edit. The client refreshes on conflict and the user can retry. Personal views use an independent version so a second device cannot silently overwrite them. The account holds all saved personal views. Discussion uses one Chat thread per task, shared across project views. Keeping a second comment stream in Projects would duplicate moderation, retention and access checks. Publication is a separate manager action with its own version and read grant, so a progress reader can follow a project without access to the work behind it. The API replaces the readable portion of the project's work in one request, so request size grows with the number of customized tasks.
