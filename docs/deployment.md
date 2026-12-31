# Deployment, backups and monitoring

Starting with Docker Compose is described in the [README](../README.md#quick-start-docker), every
setting under [Configuration](configuration.md).

## Kubernetes

[`deploy/kubernetes`](../deploy/kubernetes) runs TaskCraft with several replicas (attachments in
S3-compatible storage, PostgreSQL outside the cluster or from an operator), a disruption budget,
an autoscaler, an ingress with the timeouts live updates need, and a nightly backup job that keeps
14 days on a volume:

```bash
cp deploy/kubernetes/secret.example.yaml deploy/kubernetes/secret.yaml   # git-ignored
$EDITOR deploy/kubernetes/{secret,configmap,ingress}.yaml               # database, bucket, host
kubectl apply -k deploy/kubernetes
```

Replicas need no sticky sessions: live updates, scheduled automation, e-mail and webhook delivery
coordinate through PostgreSQL. The manifests use the published image,
`ghcr.io/ortic/taskcraft:latest`; set a version, or an image of your own (`docker build -t
<registry>/taskcraft .`), under `images:` in `kustomization.yaml`.

## Backup and restore

`taskcraft backup taskcraft-2026-11-12.tar.gz` writes the whole workspace — every table, taken in
one consistent snapshot while the server keeps running, and all attachments — into one file
(`--no-files` leaves the attachments out when the S3 bucket is backed up on its own). With
Docker: `docker compose exec taskcraft taskcraft backup - > taskcraft.tar.gz`.

`taskcraft restore taskcraft.tar.gz` loads it into an empty database (stop the server first; a
database that already holds a workspace is only replaced with `--force`). The schema is built up to
the backup's version, the data loaded, then this version's newer migrations run — so a backup from
an older TaskCraft restores into a newer one, while a backup from a newer one is refused before
anything is touched. Attachments go into whatever storage is configured, which also moves them
from the data directory into S3 or back.

**One project** moves to another TaskCraft with *Project settings → Export* (workspace admins): a
`.zip` with the project's workflow, issue types, fields, sprints, releases and components, its
issues with their numbers, history, comments (restricted ones stay restricted), time logs,
watchers, links between them and the files. Upload it in the other TaskCraft under
*Administration → Import → TaskCraft (project export)*: it's checked first, then imported under
the same or another key (the old keys keep working). People are matched by e-mail address; those
missing are invited or deactivated, as you choose. Mentions, `#` references and images in texts
point to what was imported. Importing the same export again skips what's already there.

## Monitoring

`/api/health` answers while the process runs, `/api/ready` while it can serve (it reports not
ready while draining connections before a stop). With `TASKCRAFT_METRICS_TOKEN` set,
`/api/metrics` serves Prometheus metrics: requests by method, route pattern and status class with
durations, database pool connections, e-mail and webhook outboxes (waiting, given up, age of the
oldest), e-mail in by outcome, live connections and counts of issues, projects and people. Each
replica reports its own requests, so scrape every replica:

```yaml
scrape_configs:
  - job_name: taskcraft
    metrics_path: /api/metrics
    authorization: { credentials: "<TASKCRAFT_METRICS_TOKEN>" }
    static_configs: [{ targets: ["taskcraft:8788"] }]
```
