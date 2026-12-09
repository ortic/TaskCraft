# TaskCraft – notes for later sessions

- Tests: they need Postgres at 127.0.0.1:55433 (user/password taskcraft), like CI:
  `docker run -d --name taskcraft-test-pg -e POSTGRES_USER=taskcraft -e POSTGRES_PASSWORD=taskcraft -e POSTGRES_DB=taskcraft -p 127.0.0.1:55433:5432 postgres:17-alpine`.
  Use `cargo test --workspace --no-fail-fast`; the full run takes more than 5 minutes, so start it in the background and read the log.
  CI also runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`.
- After adding or changing a route, regenerate the API spec with `python3 scripts/gen-openapi.py`; the lib test `spec_covers_every_route` fails otherwise.
- i18n (script lives in web/scripts, run from web/): `cd web && node scripts/i18n.mjs extract`, then add the new keys to web/src/locales/{de,fr,it}.json (append them; don't re-sort the files) and run `node scripts/i18n.mjs check de fr it`.
- Custom fields: read them from the view `project_fields` (a project's own fields plus the workspace's shared ones, `shared` = true), not from `custom_fields WHERE project_id = …`.
- The issue tracker for this repo is GitHub (ortic/TaskCraft). The Agora project management has no TaskCraft project.
- Releasing (v0.2.0 done this way, 2026-12-04): bump the version in Cargo.toml, the taskcraft-tql dep in
  crates/server/Cargo.toml, scripts/gen-openapi.py (then regenerate), web/package.json + package-lock.json,
  `cargo update -w`; rename `[Unreleased]` in CHANGELOG.md to `[x.y.z] - date`; wait for green CI on master,
  then push an annotated `vX.Y.Z` tag — .github/workflows/release.yml publishes image, binaries, GitHub release.
- CI's `cargo test` stops at the first failing test binary, so one red test can hide others behind it.
- Importer: everything (Jira backup, GitHub, GitLab, Redmine, TaskCraft export, project clone) goes through
  `importer::model::Model` + `importer::engine::run`. `Model.whole_config` (TaskCraft exports) brings the whole
  configuration and replaces the template's in created projects; clone = export model + engine with a unique origin.
- PRs from nicx come from the fork nicx/TaskCraft (maintainers may push: `gh pr checkout N`, push to
  git@github.com:nicx/TaskCraft.git <branch>). Repo merges with squash. PRs that each add locale keys
  conflict at the top of de/fr/it.json: keep both lines, rerun `i18n.mjs extract` (sorts messages.json).
- The e2e test "customers … priced per customer" (journey.spec.ts ~l.639, expects "300") and "git: a token for creating branches
  from issues" (60 s timeout) are flaky: `gh run rerun <id> --failed` before blaming a PR.
- No git identity is set in the environment. Earlier sessions committed with `-c user.name=… -c user.email=…` as the repo owner.
- New @tiptap/* packages: install the exact version the others are on (`npm install @tiptap/x@3.33.1`); a caret range pulls a newer core and npm fails with ERESOLVE.
