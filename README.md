# TaskCraft

Self-hosted issue and project management: boards and backlogs, sprints, timelines, a query language,
reports, automation and a service desk. One Rust binary plus PostgreSQL. Imports from Jira, GitHub,
GitLab, Redmine and CSV, and works as a pair with the wiki
[WikiCraft](https://github.com/ortic/WikiCraft).

**Website:** <https://ortic.github.io/TaskCraft/>: features, screenshots and how to get started.

![A sprint board in TaskCraft](site/screenshots/board.png)

## Features

- **Plan and track**: projects from templates, epics to sub-tasks, custom fields, workflows with rules and approvals, releases, recurring issues
- **Views**: board, backlog, list, timeline, calendar, dashboards and a portfolio across projects, updated live as others work
- **Search** with a query language (TQL), saved filters and subscriptions, also inside attached files
- **Reports** replayed from the issues' history: burndown, velocity, cumulative flow, cycle time, workload
- **Time and customers**: timers, timesheets, time reports, hourly rates and closed periods
- **Service desk**: e-mail in, request forms, a portal for requesters, service levels
- **Test management** and an **asset inventory**, linked to issues
- **Automation**: rules, schedules, sandboxed scripts and extensions
- **Integrations**: GitHub, GitLab and other Git servers, WikiCraft, REST API, webhooks, chat channels, a command-line client
- **AI, if you want it**: a built-in MCP server, thread summaries and search in plain words with Claude or a model in your own network, coding agents that prepare pull requests
- **Permissions and sign-in**: project roles, private issues, audit log; OpenID Connect, GitHub, LDAP / Active Directory, SAML and SCIM; two-factor authentication and passkeys
- **For everyone**: English, German, French, Italian, Spanish and Russian; light, dark and high-contrast themes; phone layout; checked against WCAG 2.2 AA

The [full feature list](docs/features.md) has the details.

## Quick start (Docker)

The image [`ghcr.io/ortic/taskcraft`](https://github.com/ortic/TaskCraft/pkgs/container/taskcraft) runs on
x86-64 and ARM. With PostgreSQL next to it, in a new directory:

```bash
curl -LO https://raw.githubusercontent.com/ortic/TaskCraft/master/deploy/docker-compose.yml
echo "TASKCRAFT_DB_PASSWORD=$(openssl rand -hex 16)" > .env   # keep this file: the database has this password
docker compose up -d
open http://localhost:8788    # the first visit sets up the workspace (with sample data if you like)
```

To update, make a [backup](docs/deployment.md#backup-and-restore), then run `docker compose pull && docker compose up -d`.
`latest` is the newest release; `TASKCRAFT_VERSION=0.3.0` in `.env` stays with one version. The
[changelog](CHANGELOG.md) says what is new.

Other ways: Linux binaries with each [release](https://github.com/ortic/TaskCraft/releases/latest), manifests for
[Kubernetes](docs/deployment.md#kubernetes), or `docker compose up -d` in a clone of this repository, which builds
the image from source (needed for [SAML](docs/configuration.md#sign-in-sso-ldap--active-directory-saml)).

## Documentation

| For | Page | What is in it |
|---|---|---|
| Everyone | [User guide](docs/user-guide.md) | working with issues, boards, sprints and search |
| | [Features](docs/features.md) | the full list, with the [query language](docs/features.md#tql-the-query-language) |
| | [Command line](docs/command-line.md) | `tc` for everyday work, `taskcraft` for the server |
| Admins | [Admin guide](docs/admin-guide.md) | the workspace, people, projects, privacy, running TaskCraft |
| | [Configuration](docs/configuration.md) | every setting; sign-in with SSO, LDAP / Active Directory, SAML; e-mail out and in |
| | [Deployment](docs/deployment.md) | Kubernetes, backup and restore, monitoring |
| | [Security](docs/security.md) | how sign-in, sessions and uploads are protected |
| | [Service desk portal](docs/service-desk.md) | what requesters see and do, request forms |
| | [Migrating to TaskCraft](docs/migrating.md) | planning a move, the trial run, troubleshooting |
| | [Importing](docs/importing.md) | Jira, GitHub, GitLab and Redmine: what maps to what |
| Integrations | [WikiCraft and Git](docs/integrations.md) | linked pages, branches and pull requests on issues |
| | [API and webhooks](docs/api.md) | REST endpoints, OpenAPI, webhooks |
| | [AI features](docs/ai.md) | choosing a model, AI assistants (MCP) |
| | [AI coding agents](docs/agents.md) | agents that work on issues, and their runner |
| | [Extensions and scripts](docs/extensions.md) | writing your own actions, handlers and API routes |
| Contributors | [Development](docs/development.md) | building, tests, architecture |
| | [Translating](docs/translating.md) | adding or completing a language |
| | [Roadmap](PLAN.md) | what is planned |

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
