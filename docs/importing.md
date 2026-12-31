# Importing from another tracker

What each importer reads and how every field maps. How to plan a move is in
[Migrating to TaskCraft](migrating.md).

*Administration → Import* (owners and administrators; also linked from *Projects* and from an
empty workspace) brings projects over from **Jira** (its XML site backup) and from the APIs of
**GitHub**, **GitLab** and **Redmine**. Every source goes the same way: TaskCraft reads it and shows what it holds (nothing
changes yet), you choose per project — *a new project* (with a key), *an existing project* or
*leave it out* — and what happens to people without an account here, *Test the import* runs it
without changing anything, and *Import* runs it in the background (the page can be left and
reloaded) and ends with a report and links to the projects. An import is one transaction: it
lands completely or not at all. Imports tell nobody (no e-mails, notifications, webhooks or
automation), and importing the same source again skips what's already there — so a later import
brings in just the new issues. People are matched by e-mail address, then name; *prepare
invitations* gives the others invited accounts (nobody is e-mailed; send the invitations from
*Users*), *keep them as deactivated accounts* keeps their names on their work.

## Jira (XML site backup)

Trackers that write an **XML site backup** — a `.zip` with `entities.xml`, often
`activeobjects.xml` (boards and sprints) and the attachments under `data/attachments` — move over
completely: people, projects, issues with their numbers, descriptions and comments (wiki markup
converted, mentions pointing to the people, embedded images to the imported files), time logs,
attachments, links (blocks, relates, duplicates, clones; sub-task and epic links become parents),
watchers, labels, components, fix versions, sprints, original and remaining estimates and story
points, issue security levels (private issues stay private; the levels are seen by the project's
members until you change them), comments restricted to a group or role (for the project's members
here), and the history of status, assignee, priority, sprint, estimate and points changes with
their times and authors, so burndown, velocity, cumulative flow, cycle time and created vs resolved
show the past as it was.

**In the browser**: *Administration → Import*, *Jira (XML backup)*.

1. Download the XML site backup from the other tracker (with attachments).
2. Choose the `.zip` and *Upload and check*. Uploads go up to `TASKCRAFT_MAX_UPLOAD_MB`; the file is
   kept for a day at most and deleted once it's imported.
3. The check lists each project with its key and its issues, comments, time logs, attachments and
   links, and how many of the people named in it already have an account here. Choose per project:
   *a new project* (same key or another one), *an existing project*, or *leave it out*; and for
   people without an account: *prepare invitations* (invited accounts — nobody is e-mailed; send
   the invitations from *Users* when you're ready; people inactive in the backup get deactivated
   accounts) or *keep them as deactivated accounts*.
4. *Test the import* runs it without changing anything; *Import* runs it for real in the
   background (the page can be left and reloaded) and ends with a report and links to the projects.

**On the command line** (no size limit; the workspace must be set up):

```bash
taskcraft import-backup backup.zip --dry-run          # what would happen
taskcraft import-backup backup.zip                     # everything, under the same keys
taskcraft import-backup backup/ --project OLD=NEW --skip TEST --people deactivated
```

`--project OLD=NEW` imports under another key (an existing project or a new one), `--only KEY` /
`--skip KEY` choose projects, `--people invite|deactivated|skip`, `--attachments DIR` when the files
sit elsewhere, `--time-zone Europe/Zurich` when the backup's times are the server's local time,
`--template` for the projects it creates (default: scrum with sprints, else kanban), `--as EMAIL`
to run as another administrator.

How it maps: people are matched by e-mail address, then name; issue numbers stay when they're free
in the target project, and every former key (renamed projects, issues moved in the other tracker,
another key here) keeps working as a link; types, statuses and priorities are matched by name
(missing statuses and types are created and put on the boards); an issue with a resolution is
done, resolved at its resolution date; components, fix versions and affected versions (in repeated
columns or comma separated in one);
values of other custom fields are reported, not imported.

## From an API: GitHub, GitLab, Redmine

TaskCraft reads the projects through the tracker's REST API with a token you enter. The token is
used for reading and, while importing, for downloading attachments — it is kept in memory for
that and never stored or logged (after a reload of the page, enter it again). What was read is
kept like an uploaded backup, a day at most. Requests go only to the server you name (and the
hosts it keeps files on); servers on private or loopback addresses — an in-house server — are
refused unless `TASKCRAFT_IMPORT_ALLOW_PRIVATE=true`. Rate limits are waited out (the progress
says until when), and everything is read page by page.

**GitHub** (github.com, or GitHub Enterprise Server by its address): a personal access token —
fine-grained (repository access to the repositories, *Issues* and *Metadata*: read) or classic
(`repo` for private repositories, none for public ones). Public repositories can also be read
without a token, but GitHub then allows 60 requests an hour. Choose repositories as `owner/repo`
or list an owner's (or the token's own) repositories. Each repository becomes a project (key
from its name, e.g. `octo/web-shop` → `WEBSHOP`).

| GitHub | TaskCraft |
|---|---|
| issue `#12` (pull requests are left out) | `KEY-12` (the number is kept when it's free) |
| title, body (Markdown) | title, description: `@login` mentions point to the people, `#12` and `owner/repo#12` to the imported issues, files attached in the text (`user-attachments`) are downloaded into TaskCraft and the links point to them |
| open / closed (completed, not planned, duplicate) | the first to-do status / the first done status with the resolution *Done*, *Won't do* or *Duplicate* |
| issue type (organizations that use them), else a `bug` label | issue type (*Feature* and others are created), else *Bug* or *Task* |
| labels, milestone (with its due date) | labels, release (closed milestones are released) |
| assignees, author | the first assignee; the others watch; reporter |
| comments | comments with their authors and dates |
| sub-issues | parents |
| timeline: closed, reopened, assigned, labeled, milestoned, renamed | history, so created vs resolved, cycle time and cumulative flow replay it |

People are matched by their public e-mail address, then by name; others get accounts named after
their GitHub name (or login). Not imported: pull requests, reactions, projects (boards) and their
fields, locked conversations' state, and attachments of private repositories (GitHub serves those
to signed-in browsers only — the import reports them and keeps the links).

**GitLab** (gitlab.com, or a self-managed GitLab by its address): a personal, group or project
access token with the `read_api` scope. Public projects can be read without one (without
confidential issues and internal notes). Choose projects as `group/project` (subgroups too) or
list a group's, a user's or the token's own projects.

| GitLab | TaskCraft |
|---|---|
| issue `#12` (its `iid`) | `KEY-12` (the number is kept when it's free) |
| title, description (Markdown) | as above: mentions, `#12` and `group/project#12` references, uploads (`/uploads/…`) downloaded and linked |
| opened / closed | the first to-do status / the first done status (*Done*) |
| type: issue (a `bug` label: *Bug*), incident, test case, task | *Task* / *Bug*, *Incident*, *Test case* (created when missing) |
| labels (scoped labels like `priority::high` too) | labels |
| assignees, author | the first assignee; the others watch; reporter |
| milestone (project or group), weight, due date | release, story points, due date |
| time estimate, time spent | estimate; a time log per *added … of time spent* note (its author and day), and the rest the notes don't explain for the assignee on the closing day |
| comments; internal notes | comments; internal ones are for the project's members (not viewers or guests) |
| confidential issues | private issues with the security level *Confidential* (created when missing; the project's members see them, which you can change in its settings) |
| issue links (relates to, blocks, is blocked by) | links |
| epic (where the server has them) | a parent issue of the type *Epic* |
| state, label and milestone events; notes about assignees and titles | history, as the reports replay it |

People are matched by their public e-mail address (all addresses with an administrator's token),
then by name; blocked or deactivated GitLab accounts become deactivated accounts. Not imported:
merge requests, tasks' place under their issue (they're imported as issues of the type *Task*),
reactions, iterations, health status, and changes of other fields.

**Redmine** (any server with *Administration → Settings → API → Enable REST web service* on): the
server's address and an API key (*My account → API access key*). An administrator's key also
brings watchers, e-mail addresses, locked accounts and the definitions of custom fields — without
one, the check says what's missing and custom fields get their kind from their values. Choose
projects by identifier (or list them, a parent's subprojects too); each project's subprojects come
along and each becomes a project of its own (the check and the report name the parent). Texts are
read as Textile or Markdown as the server writes them: the check finds out from the texts, and you
can change it before importing (`--markup` on the command line).

| Redmine | TaskCraft |
|---|---|
| issue `#123` | `KEY-123` when the number is free in the project (else a new number, and `KEY-123` of the project's suggested key keeps working) |
| subject, description (Textile or Markdown) | title, description: headings, lists, code, links, `!image.png!` and `attachment:file` pointing to the imported files, `#123` to the imported issues, `@login` to the people |
| tracker | issue type (by name, created when missing) |
| status | status by name; in projects the import creates, the statuses keep Redmine's meaning (closed ones are done, others aren't; missing ones like *Rejected* are created) |
| closed as *Rejected* / *Duplicate* / otherwise | resolution *Won't do* / *Duplicate* / *Done* |
| priority | priority by name (*Low*, *Normal*, *High*, *Urgent*), else by its place in the list (*Immediate* is urgent) |
| category, target version | component, release (shared versions too) |
| parent task | parent (across projects too) |
| start and due date, estimated time | start and due date, estimate |
| custom fields (string, text, integer, float, date, boolean, list, enumeration, key/value, user, link) | custom fields of the project, created by name and kind when missing (lists as selects, multiple ones as multi-selects, versions as text) |
| journal notes; private notes | comments; private ones are for the project's members (not viewers or guests) |
| journal details (status, assignee, priority, tracker, subject, description, due date, estimate, category, version, parent) | history, as the reports replay it |
| time entries (user, hours, day, activity, comment) | time logs by their authors on their days; the activity becomes their time category (created when missing, not billable until an admin says so) |
| attachments | attachments, downloaded with the API key |
| relations: relates, duplicates, blocks, precedes / follows, copied to / from | links: relates, duplicates, blocks (precedes counts as blocks), clones |
| watchers (with an administrator's key) | watchers |
| private issues | private issues with the security level *Private* (created when missing; the project's members see them, which you can change in its settings) |

Not imported: the percentage done (the report counts the issues that had one), time logged on a
project rather than an issue, changes of custom fields in the history, wiki, forums, news,
documents and repositories.

```bash
export TASKCRAFT_IMPORT_TOKEN=github_pat_…        # not on the command line
taskcraft import-github octo/web octo/api --dry-run
taskcraft import-github octo/web --project octo/web=WEB --people deactivated
taskcraft import-github --url https://github.example.com corp/portal
TASKCRAFT_IMPORT_TOKEN=glpat-… taskcraft import-gitlab acme/web acme/platform/api
TASKCRAFT_IMPORT_TOKEN=… taskcraft import-redmine --url https://redmine.example.com shop --skip shop-legacy
```

The command-line imports take the same options as `import-backup` (`--dry-run`, `--project
OLD=NEW`, `--skip`, `--people`, `--template`, `--as`) and read and import in one go.
