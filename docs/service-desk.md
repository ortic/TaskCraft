# Service desk portal

Requesters — people without an account who wrote in by e-mail or sent a request form — follow
their requests at `/portal` (it needs outgoing e-mail, `TASKCRAFT_SMTP_URL`):

- **Signing in**: they give their e-mail address and get a link that works once, within 30
  minutes. The answer is the same whether the address has requests or not; links go out only to
  addresses with requests, at most 3 per quarter hour, and each IP address may ask 10 times per
  quarter hour. The portal session (7 days) is a cookie of its own, sent only to `/api/portal`: it
  never signs anyone in to TaskCraft. Behind a reverse proxy the client's address is taken from
  `X-Forwarded-For` (the last public address in it), since the proxy is on a private network.
- **What they see**: their own requests in every project — title, status in plain words (open, in
  progress, resolved), opened and last updated (by what they can see), the description, the files
  they added, their own messages and the comments marked *Visible to the requester*, with the
  author's name. Never internal comments, other files, other people's requests, e-mail addresses
  of the team or anything else of the workspace (mentions show as plain names).
- **What they do**: answer (a comment by them, like an answer by e-mail: watchers are told, the
  service-level clock keeps running), add files (up to 5 per message, 20 MB together or
  `TASKCRAFT_MAX_UPLOAD_MB` if smaller, 30 messages per hour) and — where *Project settings →
  Service desk* allows it — mark a request resolved: it moves to the first done status (or the one
  chosen there), in their name.

**Request forms**: *Project settings → Service desk* publishes a project's form at
`/portal/forms/<key>` (or a short name of its own, like `/portal/forms/it-help`), listed on the
portal's start page unless switched off. The admin sets the title, an introduction, the message
after sending, a WikiCraft space whose matching pages are suggested while the requester types the
summary (perhaps one already answers it), and the fields: a summary and the e-mail address always, the description and name
not asked / optional / required, a choice of issue types, a priority (low to urgent) and the
project's custom fields (except people fields), each optional or required. A submission becomes an
issue with the sender as requester (requesters signed in to the portal send it under their
address) and gets an acknowledgement with the portal link — and "reply to this e-mail" only when
the project takes e-mail. Against spam, without outside services: a hidden field people never see
(bots that fill it are told it worked), a minimum fill time of 3 seconds (the form carries a
signed time stamp, valid for a day), 20 requests per IP address and 5 per e-mail address and hour,
and size limits (summary 200 characters, texts 20,000).

On the team's side, the issue shows the requester and where the request came from (by e-mail, the
request form or the portal), comments written in the portal are marked, and so are the comments
the requester sees.
