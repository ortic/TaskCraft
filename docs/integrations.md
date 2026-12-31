# Integrations: WikiCraft and Git

Other ways in: the [API and webhooks](api.md), [AI assistants (MCP)](ai.md#ai-assistants-mcp),
[e-mail in](configuration.md#e-mail-in) and [extensions](extensions.md).

## WikiCraft

TaskCraft and WikiCraft work as a pair:

- **In TaskCraft**: link wiki pages to issues (their titles and spaces are looked up live), give
  each project a wiki space (the *Docs* tab shows its recent pages and searches them), and write
  pages from your work — a spec page from an issue, a **sprint review** page when a sprint ends
  (goal, figures, finished and unfinished work, retro sections), **release notes** grouped by
  issue type.
- **In WikiCraft**: TaskCraft issue chips with live status, live issue tables from TQL queries
  (`/taskcraft`), "Linked issues" on pages that issues link, and creating a TaskCraft issue from
  selected text (WikiCraft's side, configured with `WIKICRAFT_TASKCRAFT_URL` and
  `WIKICRAFT_TASKCRAFT_TOKEN`).

Connect TaskCraft to WikiCraft with `TASKCRAFT_WIKICRAFT_URL` and a WikiCraft API token
(`TASKCRAFT_WIKICRAFT_TOKEN`, used for everyone), or let people connect their own token under
*Profile & settings* so page lookups respect their own wiki permissions. For the other direction,
create a read-only TaskCraft token (*Profile & settings → API tokens*) for WikiCraft.

## Git

Connect repositories in *Project settings → Integrations → Git*: pick GitHub, GitLab or *Other*,
give the repository's web address, and TaskCraft shows the webhook address and a secret — the
secret only once (make a new one there if it gets lost), with the setup steps:

| Provider | Webhook address | Authenticity | Events |
|---|---|---|---|
| GitHub (also Gitea, Forgejo) | `POST /api/integrations/git/github/{key}` | `X-Hub-Signature-256` (HMAC-SHA256 of the body with the secret) | `push`, `pull_request` (content type `application/json`) |
| GitLab | `POST /api/integrations/git/gitlab/{key}` | `X-Gitlab-Token: <secret>` | Push events, Merge request events |
| Other | `POST /api/integrations/git/generic/{key}` | `X-TaskCraft-Token: <secret>` or `X-Hub-Signature-256` | the JSON below |

Issue keys (`WEB-12`, any case, at word boundaries — also under a project's former keys) are
found in commit messages, branch names and pull request titles, descriptions and source branches.
Each one becomes a *development link* on the issue (one per address: commits, branches, pull
requests with their state open / merged / closed, author and time), shown in the issue's
*Development* section, with a history entry. Only issues of the repository's own project are
linked. Optional rules per project: *when a branch is pushed or a pull request opened* and *when a
pull request is merged*, move the linked issues to a status — as Automation, only forward in the
workflow and, in restricted workflows, only along allowed transitions. *Branch name* on an issue
copies `web-12-short-title` (or `git checkout -b …`).

**Create the branch from the issue**: give a connected repository a token for its server's API
(*Create branches…* next to the repository; GitHub and GitHub Enterprise, GitLab, Gitea and
Forgejo; write access to code and pull requests — it's tried when saved, the default branch is
read, and it's never shown again). *Create branch* on an issue then offers the suggested name
and a base branch, creates the branch through the API and links it at once — the "work started"
rule applies, and the first push doesn't double it. Optionally a **draft pull / merge request**
opens with the issue's key and title (GitHub needs a commit for that: an empty first commit is
added; a server that refuses a pull request without changes leaves the branch and says so).
Who may do this is a project permission (*Create branches and pull requests*, members by
default). Also `POST /api/issues/{KEY}/branch` (`name`, `base`, `integrationId`, `pullRequest`)
and the MCP tool `create_branch`. Requests to a Git server on a private address need
`TASKCRAFT_WEBHOOK_ALLOW_PRIVATE=true`.

**Pull requests live**: next to open / merged / closed, a pull request shows whether it's a
draft, its checks (running, passed, failed), where its reviews stand and who was asked — from
the webhook events `pull_request`, `pull_request_review`, `check_suite`, `check_run` and
`status` (GitHub, Gitea, Forgejo) and merge request and pipeline events (GitLab). Enable those
events on the repository's webhook.

The generic format, every part optional:

```json
{
  "commits": [{"sha": "3f2a9c1", "message": "WEB-12 Fix the login timeout", "url": "https://git.example.com/shop/commit/3f2a9c1",
               "author": "Max", "timestamp": "2026-11-12T10:00:00Z"}],
  "branch": {"name": "web-12-login-timeout", "url": "https://git.example.com/shop/tree/web-12-login-timeout", "author": "Max"},
  "pullRequest": {"number": 7, "title": "Fix the login timeout", "body": "Closes WEB-12", "url": "https://git.example.com/shop/pulls/7",
                  "state": "open", "author": "Max", "branch": "web-12-login-timeout"}
}
```

`state` is `open`, `merged` or `closed`; commit and branch addresses default to
`<repository>/commit/<sha>` and `<repository>/tree/<branch>`.

```bash
curl -X POST "$WEBHOOK" -H 'Content-Type: application/json' -H "X-TaskCraft-Token: $SECRET" \
  -d '{"commits": [{"sha": "3f2a9c1", "message": "WEB-12 Fix the login timeout"}]}'
```
