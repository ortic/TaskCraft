# TaskCraft features

The full list. The [README](../README.md) has the short one.

## Plan and track

- **Projects from templates**: scrum, kanban, issue tracker and work plan, each with its own
  workflow, issue types, fields and board; **subprojects** (three levels) whose issues, reports
  and time the parent project's views can include
- **Issues**: rich-text descriptions with checklists, `@mentions` and `#issue` references; type
  (epics, stories, tasks, bugs, sub-tasks, your own), status, priority, assignee, reporter, labels,
  epic / parent, sprint, releases (fixed in, found in), components, story points, estimate and time spent, start and due
  dates, custom fields (text, number, single and multiple choice, date, person, checkbox, URL) of
  the project or **of all projects of the workspace**
- **Links** (blocks / is blocked by, relates, duplicates, clones, and **link types** of the
  workspace's own, like *causes / is caused by*, optionally a dependency) — blocked issues are
  flagged everywhere — plus web links, wiki pages and attachments (drag & drop, or pasted and
  dropped right into a description or comment, where pictures show inline)
- **Comments** with mentions and reactions, **watchers**, in-app **notifications** (also by
  e-mail: bundled a couple of minutes after, or as a daily digest at 08:00 local time), a
  full **history** of every change, **votes**, **time logs** and a weekly **timesheet**; lists
  as CSV or **Excel** (custom fields included), issues and lists printed or saved as PDF (a print view)
- **Time tracking**: an original and a remaining estimate (following the time logged, or set by
  hand — logging time can reduce it, keep it or set it anew); **time categories** (Development,
  Meetings, …) with a billable default; a **time report** grouped by person, project, issue,
  category, day, week or month (and once more inside), filtered, with a CSV of every log; a
  **timer** per person on an issue (in the top bar on every device; pause, stop and log; the
  workspace rounds it up; stopped timers wait as private drafts; reminders, and a stop at 24 hours)
- **Test management**: versioned test cases with steps or Given / When / Then scenarios, in
  folders; coverage of issues; test plans (by hand or by a filter) and run templates; test runs
  with a result, comment and files per step, shared by several testers; failure → bug in one
  click; reports (pass rates, history, flaky cases, coverage) and release readiness; TQL
  `hasTests`, `testResult = failed`, `testRun = "Regression"`
- **Asset inventory**: laptops, servers, services, rooms — in sets with their own roles; asset
  types with custom fields (also references to other assets), tags like `LT-0042`, owners,
  categories; *depends on* / *installed in* relations with a graph of what's affected; issues
  name their assets (TQL `asset = "LT-0042"`, `asset.type = Laptop`) and requesters pick their
  own on the portal; CSV import with mapping and a dry run, CSV export; rules such as "30 days
  before the warranty ends, create an issue for the owner"
- **Customers**: organizations with a customer number and a contact (one list with the service
  desk's requester organizations); projects and their subprojects belong to a customer, a time
  log can name another one; the time report by customer (billable vs internal, per month), a
  dashboard widget, **hourly rates** per customer / person / category with amounts in the report
  and CSV for admins, **closed periods** for billed time, TQL `customer = "Acme"`
- **Workflows**: statuses in three categories (to do, in progress, done); free or restricted
  transitions with a transition matrix; **rules per status** — who may move issues there (everyone,
  project admins or chosen teams), the fields an issue needs to get there, a comment asked for —
  with a small form that asks for what's missing on the board, in the issue and in bulk changes;
  **resolutions** (Done, Won't do, Duplicate, … per project) set when an issue is done; **fields
  per issue type** — which ones a type hides and which it requires
- **Approvals**: a status can wait for a decision — approvers from people, teams, project roles,
  a person field, the assignee, the reporter or the requester (on the portal); several steps in
  sequence or in parallel; quorums (one, all, a number, a share); decisions on the issue, from
  *Waiting for my approval* or from the e-mail's link, with a comment or handed to someone
  else; substitutes for people away; reminders and timeouts; the approved and rejected moves
  follow the decision and can't be taken by hand; TQL `approval = pending`, `approver = me()`;
  automation triggers; service-level clocks that pause; history and audit log
  (`GET /approvals`, `GET /issues/{KEY}/approvals`, `POST /approvals/{id}/decide`, `/delegate`)
- **Move issues to another project** (the old key keeps working; type, status and custom fields are mapped, sub-tasks move along)
- **CSV import** with column mapping and a dry run: statuses, types, people, sprints and releases matched by name (missing statuses created and put on the board); issue numbers kept when the project key stays, other keys keep working as links; parents by key or id; times in hours, durations or seconds, booked to whoever did the work; people who haven't joined yet or have left keep their issues; wiki-markup descriptions converted
- **Migration from another tracker**: upload its XML site backup (.zip) in the browser, check what it holds, choose projects and how people come over, and import people, projects, issues with their numbers, comments, time logs, attachments, links, watchers, components, releases, sprints and the history the reports replay (see [Migrating from another tracker](importing.md))
- **Trash** with restore, clone, bulk changes, CSV export

## Views

- **Board**: columns of statuses, drag & drop with ranking, **WIP limits**, swimlanes (people,
  epics, priority, type), quick filters, a person filter and **ageing dots** on cards that sit
  in one status too long
- **Backlog**: ranked, drag issues between sprints and the backlog, epic panel with progress,
  inline creation, start / complete sprints (unfinished work moves on), and a planning hint from
  your recent velocity ("21 of ~22 pts")
- **List**: any query as a table — choose columns, sort, group, edit status / priority / assignee
  in place, select many and change them at once; **saved filters**, private or shared, starred
  into the sidebar, and **subscriptions**: a filter's results e-mailed on a schedule
- **Timeline**: epics and issues on a calendar, drag to reschedule, dependency arrows with
  conflict warnings; **Calendar**: issues by due or start date, drag to another day
- **My work**: assigned, recently viewed, watching, reported, finished; activity of your projects
- **Time off**: absences (whole or half days; why only for the person and admins) with a
  substitute who hears about new assignments and missed goals; public holidays per region
  calendar; "away until …" in pickers, mentions, the portfolio and the calendar; each sprint's
  capacity — working days minus holidays and absences, per person
- **Calendar feeds**: secret iCalendar addresses for your own calendar app — your work, a saved
  filter or a project (due dates, sprints, releases), read as you; `.ics` downloads of a search
- **Command palette** (Ctrl K) and keyboard shortcuts (`c` creates an issue)

## TQL, the query language

```text
project = WEB and sprint in openSprints() and assignee = me() order by rank
type = Bug and priority >= high and created > -14d
due < endOfWeek() and category != done
labels is empty or assignee is empty
"Customer tier" = Gold                      (custom fields by name)
login timeout                               (bare words search titles, descriptions and files)
```

Words are matched as they start (`log` finds `login`) and by their stem in the workspace's
language (`invoices` finds `invoice`, `Häuser` finds `Haus`; English, German, French, Italian or
Russian, following *Administration → Default language*). Bare words and `text ~` also search the names of
files on issues and the text inside them: PDFs, Word, Excel and PowerPoint files, OpenDocument
files, HTML and plain text (the first 100 000 characters, read in the background after an upload).
Results mark the words found and show the passage of the description, comment or file they are in.

Fields: `project key title text description comment type status category priority assignee
reporter creator labels sprint version affects component parent/epic points estimate spent created
updated resolved resolution security due start remaining watcher voter votes blocked link organization customer approval approver asset asset.type hasTests testResult testRun` and custom fields. Operators `= != ~ !~ > >= < <=`,
`in (…)`, `not in`, `is [not] empty`; `and`, `or`, `not`, parentheses; `order by`. Functions:
`me()`, `now()`, `today()`, `startOfWeek()`, `endOfWeek()`, `startOfMonth()`, `endOfMonth()`,
`openSprints()`, `futureSprints()`, `closedSprints()`, `releasedVersions()`,
`unreleasedVersions()`, `withSubprojects(KEY)` (`project in withSubprojects(SHOP)`), `linkedIssues(KEY[, link type])`
(`key in linkedIssues(WEB-12, blocks)`: the issues WEB-12 blocks; `link = "is caused by"`: issues with such a link); relative dates like `-7d`, `+2w`, `-1m`. The query bar completes field
names, operators and values.

## Reports and automation

**Reports** (replayed from the issues' history, so they're right even when estimates or scope
change mid-sprint)

- Sprint **burndown** with the ideal line and scope changes, **velocity** (committed vs
  completed), **cumulative flow**, **cycle and lead time** (median and 85th percentile),
  created vs resolved, **workload** per person, project overview

**Automation**: "when an issue is created / changes status / is assigned / a field changes /
someone comments, if it matches a TQL condition, then set the status, assign, set the priority,
add or remove a label, move it into the running sprint or the backlog, comment or notify
someone". Rules can also run **on a schedule** for every issue matching a query ("every weekday
at 08:00, for issues due tomorrow: notify the assignee"), in the time zone they were set up in.

**Templates and recurring issues**: ready-made issues (title with `{date}` / `{week}` /
`{month}`, description, fields, due in N days, sub-tasks) to pick when creating an issue; with a
schedule a template creates its issue by itself.

## Service desk

**Service levels**: goals in hours per priority for the first response and for resolution; issues
show the time left, a queue lists the most urgent first, and the assignee (else the project lead)
is told when a goal is missed.

**E-mail in**: projects take e-mail — a message to `support@acme.com` (or `tasks+SUP@acme.com`)
becomes an issue, a reply becomes a comment (matched by the conversation or `[SUP-12]` in the
subject, quoted text and signatures left out), files become attachments. People act with their own
permissions; support trackers can let anyone write: the sender becomes the issue's **requester**,
gets an acknowledgement, and comments marked for them go out by e-mail, so the conversation goes
on by mail. Auto-replies, bulk mail, bounces and loops are kept out. TaskCraft reads an IMAP
mailbox or takes messages from your mail server. See [E-mail in](configuration.md#e-mail-in).

**Service desk portal**: requesters follow their requests on a small portal of their own — they
sign in with a link e-mailed to them (no account, no password), see their requests across
projects with the status in plain words, the description, their files and the comments marked
*visible to the requester* (never internal ones), answer, add files and, where the project allows
it, mark a request resolved. Projects can publish a **public request form** (title, introduction,
which fields — description, name, type, priority, custom fields — and a message after sending);
each submission becomes an issue with the sender as requester, kept free of spam by a hidden
field, a minimum fill time and rate limits, without outside services. Acknowledgements and replies
link to the request in the portal; the portal follows the visitor's browser language. See
[Service desk portal](service-desk.md). **Organizations** group requesters by customer:
people writing from an organization's mail domains join it, requests show it (TQL
`organization = Acme`), its service-level goals can be shorter, and in the portal requesters
share requests with their organization or with colleagues, who then follow and answer them.

## Overviews and interface

**Dashboards**: pages people put together from widgets — an issue list or a count for any query
or saved filter, a breakdown by status / category / assignee / priority / type / project / label /
sprint, the sprint burndown, velocity, cumulative flow, created vs resolved, recent activity, your
own open work and notes. Private or shared with everyone; every number opens the issues behind it.

**Portfolio**: the epics and releases of several projects on one timeline (bars filled as their
issues get done, late ones marked), and how much open work each team member carries across them.

**Releases**: versions with progress, release dates and a release action that moves unfinished
issues on.

**Live**: boards, backlogs and open issues update as others work (Server-Sent Events, relayed
through Postgres so it works with several replicas).

**Interface**: English, German, French, Italian, Spanish and Russian (more languages are a
JSON catalog away, see [translating](translating.md); each person picks theirs, else the workspace default, else the browser's), and e-mails in
the same language (Spanish not yet; `crates/server/locales/`; requesters without an account get the workspace
default), light, dark and high-contrast themes, phone layout, checked with axe against WCAG 2.2 AA
in the browser tests.

## Integrations, AI and extensions

**Git**: commits, branches and pull / merge requests from GitHub, GitLab (or any server, through a
small JSON format) appear on the issues whose keys they mention, with state badges on the issue and
its cards; rules move issues when a branch is pushed or a pull request is merged; a branch name
helper on every issue. See [Git integration](integrations.md#git).

**AI assistance** (optional): *Summarize the thread* on issues with longer discussions, and
*Ask in plain words* next to every search (a question becomes a TQL query you see and can change),
with the model you choose: Claude through the Anthropic API, or any model behind an
OpenAI-compatible API — also one running in your own network, so nothing leaves it (see
[AI assistance](ai.md#ai-assistance)). Only what the person asking may read is sent, and only when they
ask; until a model is set up nothing is sent anywhere, and a workspace can turn it off. **Similar issues** show while someone types a new issue's title — found in
the database, no AI needed.

**AI coding agents**: admins define agents — a name, an `@handle`, instructions, a repository —
and people assign them issues or mention them in comments. A runner you operate
(`taskcraft-runner`) works on a checkout and hands the result back: a branch and a **draft pull
request** linked to the issue, or an answer in a comment. The runner never holds the Git token
or the model key — it gets the source and asks the model through TaskCraft, with a token for
one run. Agents are accounts of their own (they see what their roles allow), start in a testing
mode, and their runs show on the issue with a live log and *Stop*. See
[AI agents](agents.md).

**Extensions and scripts**: automation rules can run a short sandboxed script that computes
fields of the issue; admins install *extensions* — a manifest and a script — for custom
automation actions, event handlers, scheduled jobs and API routes (`/api/ext/<name>/…`), each
granted only the capabilities it asks for (issues as a chosen person, HTTP to named hosts, state,
secrets), with limits on time and work, a log and an off switch. See
[Extensions](extensions.md).

**AI assistants**: a built-in [MCP](https://modelcontextprotocol.io) server — Claude & co. search
(TQL), read, create, update and link issues, comment, log time, run a timer and read sprints, boards and reports with
the user's permissions. See [AI assistants (MCP)](ai.md#ai-assistants-mcp).

## Administration and security

**Administration**: the workspace's name, logo, accent colour, default language, time zone and
date format; profile photos (cropped in the browser; admins can take one down); an **announcement** at the top of every page (until a date or until it's taken down);
**features** a workspace doesn't use — time tracking, votes, the service desk portal, automation, calendar feeds,
sharing — turned off for everyone (hidden, and refused by the API); **share links** (*Project settings →
Sharing*): read-only pages for people without an account — a status page (issues from a TQL
query) or the roadmap (epics with their progress, releases) — with an optional password and end
date, revocable at once; private issues and restricted comments never show, names only when
chosen; workspace owner / admins / members / guests; project roles (viewer, member,
admin) for people and teams, a default role per project; per project, who may delete or move
issues, plan sprints, manage releases, edit others' comments, log time for others and change
who sees an issue; **private issues**: security levels per project (by role, teams or people; a
default for new issues) — an issue with one is seen only by those, project admins and its
reporter, creator and assignee, and doesn't show up anywhere for anyone else; comments
restricted to members, project admins or a team; **personal data**: everyone downloads what
TaskCraft keeps about them (admins for anyone), and **retention** rules for the trash, the audit
log, e-mail logs and read notifications; **upload rules**: blocked file types, a size limit and
virus scanning with ClamAV for files from the app, the portal and e-mail; invitations and password-reset links;
teams; personal API tokens (read-only or read/write); signed webhooks, or readable messages for
chat channels (Slack and compatible ones like Mattermost, Microsoft Teams, Google Chat — never about
private issues or restricted comments) from webhooks and automation rules; audit log. With SMTP
configured, invitations and password-reset links are e-mailed and people can reset a forgotten
password themselves.

**Sign-in**: local passwords and single sign-on — OpenID Connect (Microsoft Entra ID, Google,
GitLab, Okta, Keycloak, Authentik, …), GitHub, LDAP / Active Directory and SAML 2.0 — with
accounts created on first sign-in, linked by verified e-mail, and provider groups mirrored into
teams (see [Sign-in](configuration.md#sign-in-sso-ldap--active-directory-saml)).

**Security**: two-factor authentication with an authenticator app (TOTP, QR code setup) and ten
one-time recovery codes; **passkeys** (WebAuthn) as the second step or to sign in without a
password; *where you're signed in* with "sign out everywhere else"; a workspace setting *Require
two-factor authentication* (off / owners and admins / everyone) — people it applies to see only the
setup until they've added a second factor — and admins reset the second factor of someone who lost
their phone. See [Security](security.md).
