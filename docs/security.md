# Security

- **Passwords** are hashed with Argon2; failed logins are throttled per e-mail address (10 per
  15 minutes, shared by all replicas). Sessions are `HttpOnly`, `SameSite=Lax` cookies (`Secure`
  with `TASKCRAFT_SECURE_COOKIES`); writes need the `x-taskcraft` header (CSRF).
- **Two-factor authentication** (*Profile & settings → Security*): an authenticator app (TOTP,
  RFC 6238, set up by QR code) with ten one-time recovery codes, and/or **passkeys**. After a
  correct password there is no session yet, only a ten-minute second step: five tries per
  sign-in, and wrong codes count against a per-person limit a new login doesn't reset; each TOTP
  code works once. A password-reset link doesn't get past the second factor either.
- **Passkeys** (WebAuthn, checked by TaskCraft itself: ES256, EdDSA and RS256 keys, signature
  counters) serve as the second step, or sign in without a password when the authenticator
  verified the person (PIN, fingerprint, face). They are bound to the host name of
  `TASKCRAFT_BASE_URL`, so that must be the address people use, over https (or `localhost`).
- **Changes to sign-in methods** (setting up the app, adding or removing a passkey) need a sign-in
  from the last 15 minutes or the password; turning the app off always needs the password. They
  are refused for API tokens, so a leaked token can't take over the account.
- **Require two-factor authentication** (*Administration → Overview*): off, owners and admins, or
  everyone. People it applies to who have no second factor yet can only set one up (or sign out);
  the last second factor can't be removed while it's required. API tokens are separate
  credentials and keep working.
- **Sessions**: *Where you're signed in* lists browsers with their last activity; sign out one or
  everywhere else. Changing the password also signs out everywhere else.
- **Uploads** (*Administration → Overview → Uploads*): blocked file endings and a size limit below
  `TASKCRAFT_MAX_UPLOAD_MB`, for files on issues from the app, the portal and e-mail. With
  `TASKCRAFT_CLAMAV_ADDRESS` every such file is sent to clamd (`INSTREAM`) before it's stored;
  infected ones are refused and recorded in the audit log (`file.infected`), and in an upload with
  several files none is stored. When the scanner can't be reached files are refused, unless
  `TASKCRAFT_CLAMAV_FAIL_OPEN=true`. E-mailed files that are refused are left out, and the
  reason is noted. Imports and backups aren't scanned: they are the admin's own data.
- **Lost phone**: admins reset someone's second factor (*Administration → Users*; only the owner
  resets admins). That removes the app and passkeys, signs the person out everywhere and deletes
  their API tokens; they sign in with their password and set up a new second factor.
