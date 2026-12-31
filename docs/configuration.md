# Configuration

TaskCraft is configured with environment variables. What admins set in the app is in the
[admin guide](admin-guide.md).

| Variable | Default | Meaning |
|---|---|---|
| `TASKCRAFT_DATABASE_URL` | `postgres://taskcraft:taskcraft@127.0.0.1:55433/taskcraft` | PostgreSQL |
| `TASKCRAFT_BIND` | `127.0.0.1:8788` | listen address |
| `TASKCRAFT_BASE_URL` | `http://127.0.0.1:8788` | public URL (links in pages, webhooks, invitations); its host name is the passkeys' relying party |
| `TASKCRAFT_DATA_DIR` | `./data` | local attachments and uploads |
| `TASKCRAFT_STATIC_DIR` | `./web/dist` | built frontend; the binary's embedded copy is used when this holds no build |
| `TASKCRAFT_S3_BUCKET` / `_ENDPOINT` / `_REGION` / `_ACCESS_KEY_ID` / `_SECRET_ACCESS_KEY` | — | attachments in S3-compatible storage |
| `TASKCRAFT_MAX_UPLOAD_MB` | `256` | largest attachment |
| `TASKCRAFT_CLAMAV_ADDRESS` | — | scan uploads with ClamAV: clamd's TCP address (`clamav:3310`) |
| `TASKCRAFT_CLAMAV_FAIL_OPEN` | `false` | `true` stores files when the scanner can't be reached (default: they're refused) |
| `TASKCRAFT_AI_PROVIDER` | — | `anthropic` or `openai-compatible`: turns on AI assistance (see [AI assistance](ai.md#ai-assistance)) |
| `TASKCRAFT_AI_BASE_URL` | Anthropic's | the model server, e.g. `http://localhost:11434/v1` |
| `TASKCRAFT_AI_API_KEY` | — | its key (Anthropic: also `ANTHROPIC_API_KEY`; local servers usually need none) |
| `TASKCRAFT_AI_MODEL` | `claude-opus-5-5` with Anthropic | the model, e.g. `llama3.1` |
| `TASKCRAFT_AI_TIMEOUT_SECS` | `180` | how long an answer may take |
| `TASKCRAFT_AI_PER_HOUR` | `60` | AI requests per person and hour |
| `TASKCRAFT_SECURE_COOKIES` | `false` | `true` behind HTTPS (an `https://` base URL also enables HSTS) |
| `TASKCRAFT_SESSION_DAYS` | `30` | session lifetime |
| `TASKCRAFT_SESSION_IDLE_MINUTES` | `0` | sign people out after this many minutes without a request (`0`: never; at least 10) |
| `TASKCRAFT_LOG_FORMAT` | `text` | `json` for log shippers |
| `TASKCRAFT_METRICS_TOKEN` | — | bearer token for Prometheus at `/api/metrics` (off without one) |
| `TASKCRAFT_WEBHOOK_ALLOW_PRIVATE` | `false` | let webhooks call private / loopback addresses |
| `TASKCRAFT_IMPORT_ALLOW_PRIVATE` | `false` | let imports from other trackers' APIs reach servers on private / loopback addresses |
| `TASKCRAFT_WIKICRAFT_URL` | — | WikiCraft for linked pages, project docs and generated pages |
| `TASKCRAFT_WIKICRAFT_TOKEN` | — | WikiCraft API token used when a person hasn't connected their own |
| `TASKCRAFT_AUTH_PROVIDERS` / `_FILE` | — | sign-in providers as a JSON list, or a file holding it (below) |
| `TASKCRAFT_GOOGLE_CLIENT_ID` / `_CLIENT_SECRET` / `_ALLOWED_DOMAINS` | — | "Continue with Google" |
| `TASKCRAFT_MICROSOFT_CLIENT_ID` / `_CLIENT_SECRET` / `_TENANT` / `_ALLOWED_DOMAINS` | — | "Continue with Microsoft" (Entra ID; the tenant id is required) |
| `TASKCRAFT_OIDC_ISSUER` / `_CLIENT_ID` / `_CLIENT_SECRET` / `_NAME` / `_ALLOWED_DOMAINS` / `_AUTO_CREATE` | — | one OpenID Connect provider (id `oidc`) |
| `TASKCRAFT_DISABLE_PASSWORD_LOGIN` | `false` | sign in through providers only (LDAP accounts still use the password form) |
| `TASKCRAFT_SMTP_URL` | — | outgoing mail: `smtps://user:pass@mail.example.com` (TLS, port 465), `smtp://user:pass@mail.example.com:587?tls=required` (STARTTLS) or `smtp://relay:25` (unencrypted, local relays only); URL-encode special characters in the password. Enables e-mailed invitations, "forgot password" and notification e-mails |
| `TASKCRAFT_MAIL_FROM` | `TaskCraft <taskcraft@localhost>` | sender of e-mails (its domain also names their Message-IDs) |
| `TASKCRAFT_IMAP_URL` | — | e-mail in: a mailbox TaskCraft reads every minute — `imaps://user:pass@imap.example.com/INBOX` (TLS, port 993), `imap://user:pass@imap.example.com/INBOX?tls=starttls` or `imap://…` (unencrypted, local servers only); `?move=Folder` moves handled messages there instead of marking them read |
| `TASKCRAFT_MAIL_IN_TOKEN` | — | e-mail in: the secret mail servers and services send to `POST /api/integrations/mail-in` (the endpoint is off without it) |

## Sign-in: SSO, LDAP / Active Directory, SAML

Local accounts (e-mail + password) work out of the box. Any number of external providers can be
added; the login page shows a button per provider, and LDAP accounts use the normal password form
("E-mail or username"). `TASKCRAFT_AUTH_PROVIDERS` (or a mounted file via
`TASKCRAFT_AUTH_PROVIDERS_FILE`) takes a JSON list:

```json
[
  {"type": "oidc", "id": "microsoft", "preset": "microsoft", "tenant": "<tenant-id>",
   "clientId": "…", "clientSecret": "…", "groupsClaim": "groups", "syncGroups": true},
  {"type": "oidc", "id": "google", "preset": "google", "clientId": "…", "clientSecret": "…",
   "allowedDomains": ["acme.com"]},
  {"type": "oidc", "id": "keycloak", "name": "Acme SSO", "issuer": "https://sso.acme.com/realms/acme",
   "clientId": "taskcraft", "clientSecret": "…"},
  {"type": "github", "id": "github", "clientId": "…", "clientSecret": "…", "allowedOrgs": ["acme"]},
  {"type": "ldap", "id": "ad", "name": "ACME directory", "url": "ldaps://dc1.acme.local",
   "bindDn": "CN=taskcraft,OU=Service,DC=acme,DC=local", "bindPassword": "…",
   "baseDn": "DC=acme,DC=local", "syncGroups": true},
  {"type": "saml", "id": "okta", "name": "Okta", "idpMetadataUrl": "https://acme.okta.com/app/…/sso/saml/metadata"}
]
```

| Type | Covers | Notes |
|---|---|---|
| `oidc` | Microsoft Entra ID (`preset: microsoft` + `tenant`), Google (`preset: google`), GitLab (`preset: gitlab`; self-hosted with `issuer`), Okta, Keycloak, Authentik, Auth0, Zitadel, … (`issuer`) | authorization code + PKCE + nonce; redirect URI `{BASE_URL}/api/auth/sso/{id}/callback`; `groupsClaim` names the claim with group names, `scopes` adds scopes |
| `github` | GitHub and GitHub Enterprise (`apiUrl`, `webUrl`) | verified primary e-mail; `allowedOrgs` restricts sign-in to organization members; callback `{BASE_URL}/api/auth/sso/{id}/callback` |
| `ldap` | OpenLDAP, Active Directory, FreeIPA, lldap, … | search with a service account (`bindDn`), then bind as the person; `startTls`; the default filter matches `uid`, `mail`, `sAMAccountName`, `userPrincipalName` (`userFilter` to override, `{username}` is escaped); `emailAttribute`, `nameAttribute`, `idAttribute`, `groupAttribute` (`memberOf`) |
| `saml` | Okta, Entra ID, ADFS, Keycloak, Shibboleth, OneLogin, … | needs a build with the cargo feature `saml` (`cargo build --release --features saml`, or `docker build --build-arg FEATURES=saml .`; it links libxml2 / libxmlsec1); SP metadata at `{BASE_URL}/api/auth/sso/{id}/metadata`, ACS `{BASE_URL}/api/auth/sso/{id}/acs`; signed responses only (no SHA-1), SP-initiated only; `idpMetadataUrl` or `idpMetadataXml`, `emailAttribute`, `nameAttribute`, `groupsAttribute` |

Common options: `name` (button label), `allowedDomains` (only these e-mail domains),
`trustEmail` (use e-mail addresses the provider doesn't mark as verified — default on for LDAP,
SAML and single-tenant Microsoft, off otherwise; `true` also allows linking existing admin
accounts), `autoCreate` (create accounts on first sign-in; default on for private providers and
for public ones restricted by `allowedDomains` / `allowedOrgs`, off for unrestricted Google /
GitHub / gitlab.com), `defaultRole` (`member` / `guest`), `syncGroups` (mirror the provider's
groups into TaskCraft **teams** — and with them the project roles those teams hold; a name already
used by a local team gets a " (provider id)" suffix instead of taking that team over).

Accounts are linked by the provider's stable subject id; on first sign-in an existing account with
the same verified e-mail is linked, and an invited person's invitation is accepted. Deactivated
people can't sign in through any provider. *Admin → Users* shows how each person signs in.
With `TASKCRAFT_DISABLE_PASSWORD_LOGIN=true`, local passwords (including invitation and
password-reset links) stop working; the first-run setup still asks for the owner's password and
signs them in, and afterwards the owner signs in through a provider with the same e-mail address
(a verified one, or set `trustEmail` for that provider).

**Provisioning (SCIM 2.0)**: sign-in creates accounts when people arrive; SCIM also takes care of
those who leave. In *Administration → Provisioning* make a token per identity provider and enter
`https://<your address>/scim/v2` and the token there (Entra ID, Okta, OneLogin, …). The provider
then creates people (an existing account with the same address is taken over), updates names and
addresses, and deactivates them — which ends their sessions and revokes their API tokens at once;
nobody is deleted, so history stays. Groups become teams, the same ones the group sync at sign-in
manages when the token names its single sign-on provider. Changes are in the audit log; the page
shows the last request and the last error per token.

## E-mail

With `TASKCRAFT_SMTP_URL` set, e-mails go through an outbox in Postgres that every replica's worker
sends from (retried with backoff for about two hours; *Administration → Overview* shows the state
and sends a test e-mail). Each person picks under *Profile & settings → Notifications* how
notifications reach them by e-mail: a **daily digest** (the default; 08:00 in their time zone,
grouped by issue), **immediately** (a burst of changes within about two minutes becomes one e-mail;
nothing is sent for what they've read or while they're using the app) or **off**. Notification
kinds they switched off aren't e-mailed either, and every e-mail links to these settings.

## E-mail in

A project admin turns e-mail on under *Project settings → E-mail*: the project then takes mail at
an address of its own (`support@acme.com`) and at any address with `+KEY` before the `@`
(`tasks+SUP@acme.com`), matched against To, Cc, Delivered-To and X-Original-To. TaskCraft gets the
mail one of two ways:

- **It reads a mailbox** every minute (`TASKCRAFT_IMAP_URL`; one replica at a time). Give TaskCraft
  a mailbox of its own and deliver or forward the projects' addresses to it. Handled messages are
  marked read (or moved, `?move=Folder`); messages that failed for a passing reason stay unread and
  are tried again. When the mailbox's user name is an e-mail address, its `+KEY` addresses are
  shown in the settings.
- **Your mail server hands messages over** to `POST /api/integrations/mail-in` with the token from
  `TASKCRAFT_MAIL_IN_TOKEN`. It answers 200 whatever became of a message (also when it was refused,
  so nothing bounces back to senders) and 503 when it should be sent again later. With Postfix:

  ```text
  # /etc/postfix/master.cf
  taskcraft unix  -       n       n       -       -       pipe
    flags=DORq user=taskcraft argv=/usr/local/bin/taskcraft-mail-in

  # /etc/postfix/transport (postmap it; main.cf: transport_maps = hash:/etc/postfix/transport)
  support@acme.com    taskcraft:
  ```

  ```sh
  #!/bin/sh
  # /usr/local/bin/taskcraft-mail-in (readable only by the pipe's user: it holds the token)
  # On trouble, exit 75 (EX_TEMPFAIL): Postfix keeps the message and tries again later.
  curl -sS --fail --max-time 120 -H 'Authorization: Bearer <token>' -H 'Content-Type: message/rfc822' \
    --data-binary @- https://tasks.example.com/api/integrations/mail-in > /dev/null || exit 75
  ```

  Mail services that post the raw message as a form (an "email" or "body-mime" field) work too;
  give them the address with `?token=<token>`.

What happens to a message:

- **Replies become comments.** The issue is found by the conversation — TaskCraft's e-mails carry
  Message-IDs naming the issue, and notification e-mails about one issue name the project's address
  as Reply-To — or by `[SUP-12]` in the subject. Quoted text ("On … wrote:", `>` lines, Outlook's
  From/Sent block) and signatures (`-- `) are left out; attached files go to the issue.
- **Other messages become issues** of the project's default type: the subject is the title, the
  text the description (HTML mail is turned into plain text and never shown as HTML), files become
  attachments (each up to `TASKCRAFT_MAX_UPLOAD_MB`; small inline images such as logos are skipped).
- **Who may write**: people with an account write from its address and act as themselves, with
  their permissions (members open issues, viewers comment). For support trackers, *Anyone* also
  lets in people without an account: the sender becomes the issue's **requester** (shown on the
  issue), gets an acknowledgement with the key and a link to the request in the
  [portal](service-desk.md), and their answers become comments. Comments stay internal unless
  *Visible to the requester* is ticked (API: `forRequester: true`, also under its earlier name
  `emailRequester`); those show in the portal and go out under the project's name with its
  address as Reply-To, so the conversation goes on by e-mail. Replies team members send by e-mail
  stay internal. The assignee (else the project
  lead) follows issues requesters open; for service levels, a team member's comment is the first
  response, the requester's own aren't.
- **Kept out**: automatic replies (`Auto-Submitted`, `X-Autoreply`, …), bulk and list mail
  (`Precedence: bulk/list/junk` — forward with an alias, not through a mailing list), bounces,
  mail from TaskCraft's own address or a project's address, senders your mail server found forged
  (`dmarc=fail` in its `Authentication-Results`), more than 30 messages per sender and hour,
  messages over 40 MB, and anything received before (same Message-ID). Acknowledgements are sent
  at most 5 times per address and hour and marked `Auto-Submitted: auto-replied`; notification
  e-mails are marked `auto-generated`.

*Project settings → E-mail* lists the latest messages and what became of each (workspace admins
also see those that reached no project); the log is kept for 90 days.
