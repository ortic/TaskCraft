# TaskCraft – notes for later sessions

- Tests: they need Postgres at 127.0.0.1:55433 (user/password taskcraft), like CI:
  `docker run -d --name taskcraft-test-pg -e POSTGRES_USER=taskcraft -e POSTGRES_PASSWORD=taskcraft -e POSTGRES_DB=taskcraft -p 127.0.0.1:55433:5432 postgres:17-alpine`.
  Use `cargo test --workspace --no-fail-fast`; the full run takes more than 5 minutes, so start it in the background and read the log.
  CI also runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`.
- After adding or changing a route, regenerate the API spec with `python3 scripts/gen-openapi.py`; the lib test `spec_covers_every_route` fails otherwise.
- i18n (script lives in web/scripts, run from web/): `cd web && node scripts/i18n.mjs extract`, then add the new keys to web/src/locales/{de,es,fr,it,ru}.json (append them; don't re-sort the files) and run `node scripts/i18n.mjs check de es fr it ru`.
- Custom fields: read them from the view `project_fields` (a project's own fields plus the workspace's shared ones, `shared` = true), not from `custom_fields WHERE project_id = …`.
- The issue tracker for this repo is GitHub (ortic/TaskCraft). The Agora project management has no TaskCraft project.
- Releasing (v0.2.0 done this way, 2026-12-04): bump the version in Cargo.toml, the taskcraft-tql dep in
  crates/server/Cargo.toml, scripts/gen-openapi.py (then regenerate), web/package.json + package-lock.json,
  `cargo update -w`; rename `[Unreleased]` in CHANGELOG.md to `[x.y.z] - date`; wait for green CI on master,
  then push an annotated `vX.Y.Z` tag — .github/workflows/release.yml publishes image, binaries, GitHub release.
- Don't build in a worktree under /tmp: it's a ~10 GB tmpfs with a quota, a cargo target fills it and then no command starts
  any more (I/O error). Set CARGO_TARGET_DIR and TMPDIR to a folder in the home directory.
- CI's `cargo test` stops at the first failing test binary, so one red test can hide others behind it.
- Importer: everything (Jira backup, GitHub, GitLab, Redmine, TaskCraft export, project clone) goes through
  `importer::model::Model` + `importer::engine::run`. `Model.whole_config` (TaskCraft exports) brings the whole
  configuration and replaces the template's in created projects; clone = export model + engine with a unique origin.
- PRs from nicx come from the fork nicx/TaskCraft (maintainers may push: `gh pr checkout N`, push to
  git@github.com:nicx/TaskCraft.git <branch>). Repo merges with squash. PRs that each add locale keys
  conflict at the top of de/fr/it.json: keep both lines, rerun `i18n.mjs extract` (sorts messages.json).
- e2e flakes: "customers … priced per customer" (expects "300") was fixed 2026-12-17 — `getByText('Saved')` also matched
  the sidebar's "Saved filters", so the test navigated away and aborted the PUT; use `{ exact: true }` for toasts.
  "git: a token for creating branches from issues" (60 s timeout): fixed in branch fix/e2e-connect-dialog (2026-12-30) — `.first()` hit the
  Close button of the previous dialog while the request was pending; pick dialogs by name. To reproduce such races, delay the request with `page.route`.
  "workflow rules ask for what a status needs" (dragTo on the board) also flaked (2026-12-09): the board/backlog
  drag handlers read React state that isn't rendered yet on a quick drop; a ref-based fix was made then.
  To debug one: the failing test's trace.zip (e2e/test-results/…) has the network log (*.network: status -1 = aborted).
- Run e2e locally: build web + `cargo build -p taskcraft`, then `cd e2e && CI=1 npx playwright test --reporter=line` (~3 min).
- No git identity is set in the environment. Earlier sessions committed with `-c user.name=… -c user.email=…` as the repo owner.
- New @tiptap/* packages: install the exact version the others are on (`npm install @tiptap/x@3.33.1`); a caret range pulls a newer core and npm fails with ERESOLVE.
- Docs (split 2026-12-31, like WikiCraft): README stays short (intro, quick start, table of pages); details go to docs/*.md. A new page is
  linked from README.md and docs/README.md; new features go into docs/features.md, new settings into docs/configuration.md.
- Deployment in this environment (2026-12-31): the published image runs from ~/deploy/taskcraft (docker compose, port 8788, own .env with the
  database password) at the project's web address. Update: set the new version in its docker-compose.yml, back up, `docker compose pull && docker compose up -d`.
