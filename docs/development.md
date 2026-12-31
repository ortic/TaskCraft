# Development

Requirements: Rust ≥ 1.94, Node 20.19+ or 22.12+, PostgreSQL ≥ 15 (or Docker).

```bash
docker run -d --name taskcraft-pg -p 127.0.0.1:55433:5432 \
  -e POSTGRES_USER=taskcraft -e POSTGRES_PASSWORD=taskcraft -e POSTGRES_DB=taskcraft postgres:17-alpine

cd web && npm install && npm run build && cd ..
cargo run -p taskcraft -- serve          # http://127.0.0.1:8788 (applies migrations)
cargo run -p taskcraft -- demo           # sample projects in an existing workspace

cd web && npm run dev                    # http://127.0.0.1:5200 with hot reload (proxies /api)

cargo test --workspace                   # unit + integration tests (fresh database per test)
```

Release builds embed `web/dist`, so the binary alone serves the app.

The single sign-on tests (`crates/server/tests/sso.rs`) run their own mock OpenID Connect provider;
the LDAP tests run when an lldap test directory is reachable and the SAML test needs
`--features saml` and a SimpleSAMLphp test IdP (both described at the top of that file).

Scale check: a workspace with 100 000 issues (history, comments, labels, time logs, epics)
and the time each of the most used pages takes; CI fails when one is slower than its budget and
shows the timings in the job summary. On a laptop every page answers in under 250 ms.

```bash
cargo test --release -p taskcraft --test scale -- --ignored     # report in target/scale-report.md
```

Browser tests (Playwright; a journey through a fresh workspace with sample data, including axe
accessibility checks):

```bash
cd web && npm run build && cd ../e2e
npm ci && npx playwright install chromium
npx playwright test          # starts the server on :8798 with a fresh database (scripts/e2e-server.sh)
```

Interface texts go through `t()` with the English text as the key; catalogs are
`web/src/locales/<code>.json` (`de`, `es`, `fr`, `it`, `ru`; `de-x-du` holds what differs with *du*). Plural forms are objects keyed by the language's
`Intl.PluralRules` categories (`one`, `many`, `other`, …); a key ending in a note like
`Done [[close]]` is translated without the note. `node web/scripts/i18n.mjs extract` refreshes
`messages.json` (every key) and `node web/scripts/i18n.mjs check de es fr it ru` lists missing
translations and lost `{placeholders}`. A new language is a new catalog: once
`web/src/locales/<code>.json` exists, the language (listed in `web/src/i18n.ts` with its own name)
shows up in the profile and workspace pickers.

## Architecture

```
web/              React 19 + Vite, TanStack Query, Tiptap (rich text), hand-drawn SVG charts
crates/tql        the query language: lexer, parser and syntax tree (no I/O)
crates/server     axum 0.8 HTTP API, sqlx / PostgreSQL, TQL → SQL, history replay for reports,
                  automation, webhooks, live updates (SSE + LISTEN/NOTIFY), WikiCraft client, Git webhooks,
                  MCP server, e-mail in (IMAP / HTTP), service desk portal → single binary
```

Every change to an issue is written to `issue_events`; the activity stream, notifications,
automation, webhooks and the flow reports all read from it.

See [PLAN.md](../PLAN.md) for the roadmap.
