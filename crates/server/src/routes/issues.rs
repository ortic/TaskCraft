//! Issue endpoints: create, read, change, move, delete and restore; search with TQL; links,
//! watchers, history, children, "my work" and CSV export.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::QueryBuilder;
use uuid::Uuid;

use crate::access::Role;
use crate::app::{AppState, new_id};
use crate::auth::{CurrentUser, User};
use crate::error::{ApiError, ApiResult};
use crate::events::{self, Event};
use crate::issues::{self, Actor, NewIssue, Summary};

/// Resolves an issue and requires a role in its project.
pub async fn issue_for(state: &AppState, user: &User, key: &str, min: Role) -> ApiResult<(Uuid, Uuid, Role)> {
    let (id, project, role) = issues::resolve(state, user, key, false).await?;
    if role < min {
        return Err(ApiError::Denied("you can only view this project".into()));
    }
    Ok((id, project, role))
}

pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(req): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<Summary>)> {
    let mut fields = req;
    let project_ref = fields.remove("projectKey").or_else(|| fields.remove("projectId")).and_then(|v| v.as_str().map(str::to_string));
    let project_ref = project_ref.ok_or_else(|| ApiError::bad("projectKey is required"))?;
    let (p, _) = super::projects::by_key(&state, &user, &project_ref, Role::Member).await?;
    let title = fields.remove("title").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let description = match (fields.remove("description"), fields.remove("descriptionMarkdown")) {
        (_, Some(Value::String(md))) => Some(crate::doc::from_markdown(&md)),
        (Some(Value::String(s)), _) => Some(crate::doc::from_plain(&s)),
        (Some(d), _) if !d.is_null() => Some(d),
        _ => None,
    };
    // placement in a backlog or board column
    let after = fields.remove("after").and_then(|v| v.as_str().and_then(|s| s.parse::<Uuid>().ok()));
    let template = fields.remove("templateId").and_then(|v| v.as_str().and_then(|s| s.parse::<Uuid>().ok()));
    let s = match template {
        Some(tid) => {
            let ok: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM issue_templates WHERE id = $1 AND project_id = $2)")
                .bind(tid)
                .bind(p.id)
                .fetch_one(&state.db)
                .await?;
            if !ok {
                return Err(ApiError::bad("that template belongs to another project"));
            }
            let mut overrides = fields;
            if !title.trim().is_empty() {
                overrides.insert("title".into(), json!(title));
            }
            if let Some(d) = description {
                overrides.insert("description".into(), d);
            }
            crate::schedule::instantiate(&state, &Actor::of(&user), tid, overrides).await?
        }
        None => issues::create(&state, &Actor::of(&user), NewIssue { project: p.id, title, description, fields }).await?,
    };
    if after.is_some() {
        let mut tx = state.db.begin().await?;
        let r = issues::rank_between(&mut tx, p.id, after, None, s.id).await?;
        sqlx::query("UPDATE issues SET rank = $2 WHERE id = $1").bind(s.id).bind(r).execute(&mut *tx).await?;
        tx.commit().await?;
    }
    Ok((StatusCode::CREATED, Json(s)))
}

#[derive(Deserialize)]
pub struct ViewQuery {
    /// `1` / `true`: count this as the caller viewing the issue (recently viewed)
    view: Option<String>,
}

pub async fn get(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>, Query(q): Query<ViewQuery>) -> ApiResult<Json<Value>> {
    let (id, _, role) = issue_for(&state, &user, &key, Role::Viewer).await?;
    let s =
        issues::for_user(&state, user.id, vec![issues::summary(&state, issues::load(&state, id).await?)]).await?.pop().ok_or(ApiError::NotFound("issue"))?;
    let description: Option<Value> = sqlx::query_scalar("SELECT description FROM issues WHERE id = $1").bind(id).fetch_one(&state.db).await?;
    let watchers: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT u.id, u.name FROM issue_watchers w JOIN users u ON u.id = w.user_id WHERE w.issue_id = $1 ORDER BY lower(u.name)")
            .bind(id)
            .fetch_all(&state.db)
            .await?;
    let voters: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT u.id, u.name FROM issue_votes v JOIN users u ON u.id = v.user_id WHERE v.issue_id = $1 ORDER BY v.created_at")
            .bind(id)
            .fetch_all(&state.db)
            .await?;
    let links: Vec<(Uuid, String, Uuid, Uuid)> =
        sqlx::query_as("SELECT id, kind, source_id, target_id FROM issue_links WHERE source_id = $1 OR target_id = $1 ORDER BY created_at")
            .bind(id)
            .fetch_all(&state.db)
            .await?;
    let other_ids: Vec<Uuid> = links.iter().map(|(_, _, s, t)| if *s == id { *t } else { *s }).collect();
    let others: std::collections::HashMap<Uuid, Summary> = issues::load_many_for(&state, user.id, &other_ids).await?.into_iter().map(|o| (o.id, o)).collect();
    let types = if links.is_empty() { Vec::new() } else { crate::links::types(&state.db, user.workspace_id).await? };
    let links: Vec<Value> = links
        .iter()
        .filter_map(|(lid, kind, src, tgt)| {
            let outward = *src == id;
            let other = others.get(if outward { tgt } else { src })?;
            let t = crate::links::find(&types, kind);
            Some(json!({
                "id": lid, "kind": kind, "label": crate::links::label(&types, kind, outward), "outward": outward,
                "dependency": t.is_some_and(|t| t.dependency), "builtin": t.is_none_or(|t| t.builtin && !t.renamed), "issue": other,
            }))
        })
        .collect();
    let web: Vec<(Uuid, String, String, String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id, url, title, kind, created_at FROM web_links WHERE issue_id = $1 ORDER BY created_at").bind(id).fetch_all(&state.db).await?;
    let attachments: Vec<(Uuid, String, String, i64, Option<String>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT a.id, a.name, a.mime, a.size, u.name, a.created_at FROM attachments a LEFT JOIN users u ON u.id = a.uploaded_by WHERE a.issue_id = $1 ORDER BY a.created_at",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let child_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM issues WHERE parent_id = $1 AND deleted_at IS NULL ORDER BY rank").bind(id).fetch_all(&state.db).await?;
    let children = issues::load_many_for(&state, user.id, &child_ids).await?;
    if q.view.as_deref().is_some_and(|v| v == "1" || v == "true") {
        let _ = sqlx::query("INSERT INTO recent_issues (user_id, issue_id) VALUES ($1, $2) ON CONFLICT (user_id, issue_id) DO UPDATE SET viewed_at = now()")
            .bind(user.id)
            .bind(id)
            .execute(&state.db)
            .await;
    }
    let mut v = serde_json::to_value(&s)?;
    v["description"] = description.unwrap_or(Value::Null);
    v["watchers"] = json!(watchers.iter().map(|(id, n)| json!({"id": id, "name": n})).collect::<Vec<_>>());
    v["watching"] = json!(watchers.iter().any(|(w, _)| *w == user.id));
    v["voters"] = json!(voters.iter().map(|(id, n)| json!({"id": id, "name": n})).collect::<Vec<_>>());
    v["voted"] = json!(voters.iter().any(|(w, _)| *w == user.id));
    v["links"] = json!(links);
    v["webLinks"] = json!(web.iter().map(|(id, u, t, k, at)| json!({"id": id, "url": u, "title": t, "kind": k, "createdAt": at})).collect::<Vec<_>>());
    v["attachments"] = json!(
        attachments
            .iter()
            .map(|(id, n, m, s, by, at)| json!({"id": id, "name": n, "mime": m, "size": s, "uploadedBy": by, "createdAt": at, "url": format!("/api/attachments/{id}")}))
            .collect::<Vec<_>>()
    );
    v["children"] = json!(children);
    v["sla"] = json!(crate::sla::for_issues(&state, &[id]).await?.remove(&id).unwrap_or_default());
    // the request it waits on, if any (GET /issues/{key}/approvals has the details)
    v["approval"] = crate::approvals::pending_of(&state, id).await?;
    // the assets it is about (the ones the caller may see)
    v["assets"] = json!(crate::assets::of_issue(&state, &user, id).await?);
    // who it was opened for (no account): by e-mail, on the request form or in the portal;
    // `mail`: comments for them are e-mailed and they can sign in to the portal
    v["requester"] = crate::mail_in::requester(&state, id)
        .await?
        .map(|r| json!({"email": r.email, "name": r.name, "mail": state.mailer.enabled(), "source": r.source}))
        .unwrap_or(Value::Null);
    if v["requester"].is_object() {
        let org: Option<(Uuid, String, bool)> =
            sqlx::query_as("SELECT o.id, o.name, r.shared FROM issue_requesters r JOIN organizations o ON o.id = r.organization_id WHERE r.issue_id = $1")
                .bind(id)
                .fetch_optional(&state.db)
                .await?;
        v["requester"]["organization"] = org.as_ref().map(|(id, name, _)| json!({"id": id, "name": name})).unwrap_or(Value::Null);
        v["requester"]["shared"] = json!(org.is_some_and(|o| o.2));
    }
    v["permissions"] = json!({"edit": role >= Role::Member, "comment": role >= Role::Viewer, "admin": role >= Role::Admin});
    Ok(Json(v))
}

pub async fn update(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(key): Path<String>,
    Json(req): Json<Map<String, Value>>,
) -> ApiResult<Json<Summary>> {
    let (id, _, _) = issue_for(&state, &user, &key, Role::Member).await?;
    let (s, _) = issues::update(&state, &Actor::of(&user), id, &req).await?;
    Ok(Json(s))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveReq {
    status_id: Option<Uuid>,
    /// present: move to this sprint (null = the backlog)
    #[serde(default, deserialize_with = "double_option")]
    sprint_id: Option<Option<Uuid>>,
    after: Option<Uuid>,
    before: Option<Uuid>,
    /// fields to set along with the move (e.g. what the target status requires) and a comment
    #[serde(default)]
    fields: Map<String, Value>,
    comment: Option<String>,
}

fn double_option<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Uuid>>, D::Error> {
    Ok(Some(Option::<Uuid>::deserialize(d)?))
}

pub async fn move_issue(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(key): Path<String>,
    Json(req): Json<MoveReq>,
) -> ApiResult<Json<Summary>> {
    let (id, _, _) = issue_for(&state, &user, &key, Role::Member).await?;
    let mut extra = req.fields;
    if let Some(c) = req.comment {
        extra.insert("comment".into(), json!(c));
    }
    Ok(Json(issues::move_issue(&state, &Actor::of(&user), id, req.status_id, req.sprint_id, req.after, req.before, &extra).await?))
}

pub async fn delete(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>) -> ApiResult<StatusCode> {
    let (id, project, role) = issue_for(&state, &user, &key, Role::Member).await?;
    crate::access::require_action(&state, project, role, "deleteIssues").await?;
    let s = issues::summary(&state, issues::load(&state, id).await?);
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE issues SET deleted_at = now(), deleted_by = $2 WHERE id = $1").bind(id).bind(user.id).execute(&mut *tx).await?;
    issues::record(&mut tx, id, project, Some(user.id), "deleted", None).await?;
    tx.commit().await?;
    events::publish(&state, Event::new(user.workspace_id, "issue").project(project).issue(id, &s.key).actor(user.id)).await;
    crate::webhooks::enqueue(&state, user.workspace_id, Some(project), "issue.deleted", json!({"issue": s})).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn restore(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>) -> ApiResult<Json<Summary>> {
    let (id, project, role) = issues::resolve(&state, &user, &key, true).await?;
    if role < Role::Member {
        return Err(ApiError::Forbidden);
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE issues SET deleted_at = NULL, deleted_by = NULL, updated_at = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    issues::record(&mut tx, id, project, Some(user.id), "restored", None).await?;
    tx.commit().await?;
    let s = issues::summary(&state, issues::load(&state, id).await?);
    events::publish(&state, Event::new(user.workspace_id, "issue").project(project).issue(id, &s.key).actor(user.id)).await;
    Ok(Json(s))
}

/// Deleted issues of a project (the trash).
pub async fn trash(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let (p, _) = super::projects::by_key(&state, &user, &key, Role::Member).await?;
    let rows: Vec<(Uuid, i32, String, Option<chrono::DateTime<chrono::Utc>>, Option<String>)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT i.id, i.number, i.title, i.deleted_at, u.name FROM issues i LEFT JOIN users u ON u.id = i.deleted_by
          WHERE i.project_id = $1 AND i.deleted_at IS NOT NULL AND {} ORDER BY i.deleted_at DESC LIMIT 200",
        crate::access::sees_issue("i", "$2")
    )))
    .bind(p.id)
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(
        rows.iter()
            .map(|(id, n, t, at, by)| json!({"id": id, "key": format!("{}-{n}", p.key), "title": t, "deletedAt": at, "deletedBy": by}))
            .collect::<Vec<_>>()
    )))
}

#[derive(Deserialize)]
pub struct BulkReq {
    ids: Vec<Uuid>,
    patch: Option<Map<String, Value>>,
    /// delete
    action: Option<String>,
}

/// Changes or deletes many issues; each one is checked and recorded like a single change.
pub async fn bulk(State(state): State<AppState>, CurrentUser(user): CurrentUser, Json(req): Json<BulkReq>) -> ApiResult<Json<Value>> {
    if req.ids.len() > 500 {
        return Err(ApiError::bad("at most 500 issues at once"));
    }
    let actor = Actor::of(&user);
    let mut done = 0;
    let mut errors = Vec::new();
    for id in &req.ids {
        let r: ApiResult<()> = async {
            let (id, project, role) = issues::resolve(&state, &user, &id.to_string(), false).await?;
            if role < Role::Member {
                return Err(ApiError::Forbidden);
            }
            if req.action.as_deref() == Some("delete") {
                crate::access::require_action(&state, project, role, "deleteIssues").await?;
                let mut tx = state.db.begin().await?;
                sqlx::query("UPDATE issues SET deleted_at = now(), deleted_by = $2 WHERE id = $1").bind(id).bind(user.id).execute(&mut *tx).await?;
                issues::record(&mut tx, id, project, Some(user.id), "deleted", None).await?;
                tx.commit().await?;
                events::publish(&state, Event::new(user.workspace_id, "issue").project(project).actor(user.id)).await;
            } else if let Some(p) = &req.patch {
                issues::update(&state, &actor, id, p).await?;
            }
            Ok(())
        }
        .await;
        match r {
            Ok(()) => done += 1,
            Err(e) => errors.push(json!({"id": id, "error": e.to_string()})),
        }
    }
    Ok(Json(json!({"updated": done, "errors": errors})))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
    limit: Option<i64>,
    offset: Option<i64>,
    /// a project key: the query is limited to it
    project: Option<String>,
    /// with `project`: its subprojects too
    #[serde(default)]
    subprojects: bool,
    /// default order when the query has none
    order: Option<String>,
    /// with each issue: where the searched words are
    #[serde(default)]
    highlight: bool,
}

pub struct SearchResult {
    pub total: i64,
    pub issues: Vec<Summary>,
    query: taskcraft_tql::Query,
    ctx: crate::query::Ctx,
}

impl SearchResult {
    /// The issues as JSON, each with its `highlight` (when something in its texts matched).
    async fn highlighted(&self, state: &AppState) -> ApiResult<Vec<Value>> {
        let mut found = crate::highlight::highlights(state, &self.ctx, &self.query, &self.issues).await?;
        Ok(self
            .issues
            .iter()
            .map(|i| {
                let mut v = json!(i);
                if let Some(h) = found.remove(&i.id) {
                    v["highlight"] = json!(h);
                }
                v
            })
            .collect())
    }
}

/// Runs a TQL query for `user` (optionally within one project).
pub async fn run_search(
    state: &AppState,
    user: &User,
    q: &str,
    project: Option<&str>,
    limit: i64,
    offset: i64,
    default_order: &str,
) -> ApiResult<SearchResult> {
    run_search_in(state, user, q, project, false, limit, offset, default_order).await
}

/// [`run_search`] within a project and (with `subprojects`) the projects below it.
#[allow(clippy::too_many_arguments)]
pub async fn run_search_in(
    state: &AppState,
    user: &User,
    q: &str,
    project: Option<&str>,
    subprojects: bool,
    limit: i64,
    offset: i64,
    default_order: &str,
) -> ApiResult<SearchResult> {
    let parsed = crate::query::parse(q)?;
    let mut ctx = crate::query::context(state, user, &parsed).await?;
    if let Some(key) = project.filter(|k| !k.is_empty()) {
        let (p, _) = super::projects::by_key(state, user, key, Role::Viewer).await?;
        ctx.visible = if subprojects {
            let tree = super::projects::tree(state, p.id).await?;
            ctx.visible.iter().copied().filter(|v| tree.contains(v)).collect()
        } else {
            vec![p.id]
        };
    }
    let from = " FROM issues i JOIN projects p ON p.id = i.project_id JOIN statuses s ON s.id = i.status_id JOIN issue_types it ON it.id = i.type_id WHERE";
    let mut count: QueryBuilder<sqlx::Postgres> = QueryBuilder::new(format!("SELECT count(*){from}"));
    crate::query::push_where(&mut count, &ctx, &parsed)?;
    let total: i64 = count.build_query_scalar().fetch_one(&state.db).await?;
    let mut ids: QueryBuilder<sqlx::Postgres> = QueryBuilder::new(format!("SELECT i.id{from}"));
    crate::query::push_where(&mut ids, &ctx, &parsed)?;
    crate::query::push_order(&mut ids, &ctx, &parsed.order, default_order)?;
    ids.push(" LIMIT ");
    ids.push_bind(limit.clamp(1, 1000));
    ids.push(" OFFSET ");
    ids.push_bind(offset.max(0));
    let ids: Vec<Uuid> = ids.build_query_scalar().fetch_all(&state.db).await?;
    let mut found = issues::load_many_for(state, user.id, &ids).await?;
    // keep the query's order
    let pos: std::collections::HashMap<Uuid, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    found.sort_by_key(|s| pos.get(&s.id).copied().unwrap_or(usize::MAX));
    Ok(SearchResult { total, issues: found, query: parsed, ctx })
}

fn default_order(o: Option<&str>) -> &'static str {
    match o {
        Some("rank") => "i.rank, i.id",
        Some("created") => "i.created_at DESC, i.id",
        Some("priority") => "i.priority DESC, i.rank, i.id",
        _ => "i.updated_at DESC, i.id",
    }
}

pub async fn search(State(state): State<AppState>, CurrentUser(user): CurrentUser, Query(q): Query<SearchQuery>) -> ApiResult<Json<Value>> {
    let r = run_search_in(
        &state,
        &user,
        &q.q,
        q.project.as_deref(),
        q.subprojects,
        q.limit.unwrap_or(100),
        q.offset.unwrap_or(0),
        default_order(q.order.as_deref()),
    )
    .await?;
    if q.highlight {
        return Ok(Json(json!({"total": r.total, "issues": r.highlighted(&state).await?})));
    }
    Ok(Json(json!({"total": r.total, "issues": r.issues})))
}

/// The columns of an export (CSV, Excel) and each issue's values; numbers stay numbers.
enum Cell {
    Text(String),
    Num(Option<f64>),
}

const EXPORT_COLUMNS: [&str; 25] = [
    "Key",
    "Title",
    "Type",
    "Status",
    "Priority",
    "Assignee",
    "Reporter",
    "Sprint",
    "Version",
    "Affects version",
    "Component",
    "Parent",
    "Points",
    "Estimate (h)",
    "Remaining (h)",
    "Spent (h)",
    "Labels",
    "Start",
    "Due",
    "Created",
    "Updated",
    "Resolved",
    "Resolution",
    "Security",
    "Votes",
];

/// The custom fields of an export: one column per field name (a shared field, or fields of the
/// same name in several projects, share one), after the built-in ones.
struct CustomColumns {
    names: Vec<String>,
    /// field id → (column, kind, option id → label)
    fields: std::collections::HashMap<String, (usize, String, std::collections::HashMap<String, String>)>,
    /// person id → name
    people: std::collections::HashMap<String, String>,
}

impl CustomColumns {
    async fn load(state: &AppState, issues: &[Summary]) -> ApiResult<Self> {
        let mut projects: Vec<Uuid> = issues.iter().map(|s| s.project_id).collect();
        projects.sort();
        projects.dedup();
        let defs: Vec<(Uuid, String, String, Value)> =
            sqlx::query_as("SELECT id, name, kind, options FROM project_fields WHERE project_id = ANY($1) ORDER BY shared DESC, position, lower(name)")
                .bind(&projects)
                .fetch_all(&state.db)
                .await?;
        let mut names: Vec<String> = Vec::new();
        let mut fields = std::collections::HashMap::new();
        for (id, name, kind, options) in defs {
            let col = match names.iter().position(|n| n.eq_ignore_ascii_case(&name)) {
                Some(c) => c,
                // a custom field named like a built-in column stays apart from it
                None if EXPORT_COLUMNS.iter().any(|b| b.eq_ignore_ascii_case(&name)) => {
                    names.push(format!("{name} (custom)"));
                    names.len() - 1
                }
                None => {
                    names.push(name);
                    names.len() - 1
                }
            };
            let labels =
                options.as_array().into_iter().flatten().filter_map(|o| Some((o["id"].as_str()?.to_string(), o["label"].as_str()?.to_string()))).collect();
            fields.insert(id.to_string(), (col, kind, labels));
        }
        let mut ids: Vec<Uuid> = Vec::new();
        for s in issues {
            for (fid, v) in s.custom.as_object().into_iter().flatten() {
                if fields.get(fid).is_some_and(|f| f.1 == "user") {
                    ids.extend(v.as_str().and_then(|u| u.parse::<Uuid>().ok()));
                }
            }
        }
        let people: Vec<(Uuid, String)> =
            if ids.is_empty() { Vec::new() } else { sqlx::query_as("SELECT id, name FROM users WHERE id = ANY($1)").bind(&ids).fetch_all(&state.db).await? };
        Ok(Self { names, fields, people: people.into_iter().map(|(id, n)| (id.to_string(), n)).collect() })
    }

    /// An issue's values, one cell per column; numbers stay numbers, choices and people by name.
    fn row(&self, s: &Summary) -> Vec<Cell> {
        let mut out: Vec<Cell> = self.names.iter().map(|_| Cell::Text(String::new())).collect();
        for (fid, v) in s.custom.as_object().into_iter().flatten() {
            let Some((col, kind, labels)) = self.fields.get(fid) else { continue };
            let label = |x: &Value| x.as_str().map(|id| labels.get(id).cloned().unwrap_or_else(|| id.to_string()));
            out[*col] = match kind.as_str() {
                "number" => Cell::Num(v.as_f64()),
                "checkbox" => Cell::Text(match v.as_bool() {
                    Some(true) => "Yes".into(),
                    Some(false) => "No".into(),
                    None => String::new(),
                }),
                "select" => Cell::Text(label(v).unwrap_or_default()),
                "multiselect" => Cell::Text(v.as_array().into_iter().flatten().filter_map(label).collect::<Vec<_>>().join(", ")),
                "user" => Cell::Text(v.as_str().map(|u| self.people.get(u).cloned().unwrap_or_default()).unwrap_or_default()),
                _ => Cell::Text(match v {
                    Value::String(t) => t.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                }),
            };
        }
        out
    }
}

fn export_row(s: &Summary) -> Vec<Cell> {
    use Cell::{Num, Text};
    let h = |m: Option<i32>| Num(m.map(|m| (m as f64 / 60.0 * 10.0).round() / 10.0));
    // several in one cell, comma separated (the import splits them again)
    let names = |l: &[issues::Named]| Text(l.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "));
    let named = |n: Option<&issues::Named>| Text(n.map(|a| a.name.clone()).unwrap_or_default());
    let when = |d: Option<chrono::DateTime<chrono::Utc>>| Text(d.map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default());
    vec![
        Text(s.key.clone()),
        Text(s.title.clone()),
        Text(s.kind.name.clone()),
        Text(s.status.name.clone()),
        Text(s.priority.to_string()),
        named(s.assignee.as_ref()),
        named(s.reporter.as_ref()),
        Text(s.sprint.as_ref().map(|a| a.name.clone()).unwrap_or_default()),
        names(&s.versions),
        names(&s.affected_versions),
        names(&s.components),
        Text(s.parent.as_ref().map(|a| a.key.clone()).unwrap_or_default()),
        Num(s.story_points),
        h(s.estimate_minutes),
        h(s.remaining_minutes),
        h(Some(s.spent_minutes)),
        Text(s.labels.join(" ")),
        Text(s.start_date.map(|d| d.to_string()).unwrap_or_default()),
        Text(s.due_date.map(|d| d.to_string()).unwrap_or_default()),
        when(Some(s.created_at)),
        when(Some(s.updated_at)),
        when(s.resolved_at),
        Text(s.resolution.clone().unwrap_or_default()),
        named(s.security.as_ref()),
        Num(Some(s.votes as f64)),
    ]
}

pub async fn search_csv(State(state): State<AppState>, CurrentUser(user): CurrentUser, Query(q): Query<SearchQuery>) -> ApiResult<Response> {
    let r = run_search_in(&state, &user, &q.q, q.project.as_deref(), q.subprojects, 1000, 0, default_order(q.order.as_deref())).await?;
    let custom = CustomColumns::load(&state, &r.issues).await?;
    let mut w = csv::Writer::from_writer(Vec::new());
    let _ = w.write_record(EXPORT_COLUMNS.iter().copied().chain(custom.names.iter().map(String::as_str)));
    // a leading = + - @ would make spreadsheets evaluate the cell
    let safe = |t: &str| if t.starts_with(['=', '+', '-', '@']) { format!("'{t}") } else { t.to_string() };
    for s in &r.issues {
        let row: Vec<String> = export_row(s)
            .into_iter()
            .chain(custom.row(s))
            .map(|c| match c {
                Cell::Text(t) => safe(&t),
                Cell::Num(n) => n.map(|n| n.to_string()).unwrap_or_default(),
            })
            .collect();
        let _ = w.write_record(row);
    }
    let body = w.into_inner().map_err(|e| ApiError::Internal(anyhow::anyhow!("csv: {e}")))?;
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"issues.csv\"")], body).into_response())
}

/// The same as an Excel workbook: a bold, frozen header row, numbers as numbers, an autofilter.
pub async fn search_xlsx(State(state): State<AppState>, CurrentUser(user): CurrentUser, Query(q): Query<SearchQuery>) -> ApiResult<Response> {
    use rust_xlsxwriter::{Format, Workbook};
    let r = run_search_in(&state, &user, &q.q, q.project.as_deref(), q.subprojects, 1000, 0, default_order(q.order.as_deref())).await?;
    let x = |e: rust_xlsxwriter::XlsxError| ApiError::Internal(anyhow::anyhow!("xlsx: {e}"));
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Issues").map_err(x)?;
    let custom = CustomColumns::load(&state, &r.issues).await?;
    let bold = Format::new().set_bold();
    let headers: Vec<&str> = EXPORT_COLUMNS.iter().copied().chain(custom.names.iter().map(String::as_str)).collect();
    for (c, h) in headers.iter().enumerate() {
        sheet.write_string_with_format(0, c as u16, *h, &bold).map_err(x)?;
    }
    for (n, s) in r.issues.iter().enumerate() {
        let row = n as u32 + 1;
        for (c, cell) in export_row(s).into_iter().chain(custom.row(s)).enumerate() {
            match cell {
                // text stays text: a formula can't sneak in
                Cell::Text(t) if !t.is_empty() => {
                    sheet.write_string(row, c as u16, t).map_err(x)?;
                }
                Cell::Num(Some(v)) => {
                    sheet.write_number(row, c as u16, v).map_err(x)?;
                }
                _ => {}
            }
        }
    }
    sheet.set_freeze_panes(1, 0).map_err(x)?;
    if !r.issues.is_empty() {
        sheet.autofilter(0, 0, r.issues.len() as u32, headers.len() as u16 - 1).map_err(x)?;
    }
    sheet.set_column_width(1, 48).map_err(x)?;
    let body = book.save_to_buffer().map_err(x)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"issues.xlsx\""),
        ],
        body,
    )
        .into_response())
}

/// Checks a query: `{"ok": true}` or the error message.
pub async fn validate(State(state): State<AppState>, CurrentUser(user): CurrentUser, Json(req): Json<Value>) -> ApiResult<Json<Value>> {
    let q = req["q"].as_str().unwrap_or("");
    let r: ApiResult<()> = async {
        let parsed = crate::query::parse(q)?;
        let ctx = crate::query::context(&state, &user, &parsed).await?;
        let mut qb: QueryBuilder<sqlx::Postgres> = QueryBuilder::new("SELECT 1 FROM issues i WHERE");
        crate::query::push_where(&mut qb, &ctx, &parsed)?;
        crate::query::push_order(&mut qb, &ctx, &parsed.order, "i.id")?;
        Ok(())
    }
    .await;
    Ok(Json(match r {
        Ok(()) => json!({"ok": true}),
        Err(e) => json!({"ok": false, "message": e.to_string()}),
    }))
}

/// Field names and values for query autocompletion.
pub async fn suggest(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Json<Value>> {
    let visible = crate::access::visible_projects(&state, &user).await?;
    let field = q.get("field").map(|f| f.to_lowercase()).unwrap_or_default();
    let values: Vec<String> = match field.as_str() {
        "" => {
            let custom: Vec<String> =
                sqlx::query_scalar("SELECT DISTINCT name FROM project_fields WHERE project_id = ANY($1)").bind(&visible).fetch_all(&state.db).await?;
            let mut all: Vec<String> = [
                "project",
                "key",
                "title",
                "text",
                "type",
                "status",
                "category",
                "priority",
                "assignee",
                "reporter",
                "labels",
                "sprint",
                "version",
                "component",
                "parent",
                "points",
                "estimate",
                "created",
                "updated",
                "resolved",
                "resolution",
                "security",
                "due",
                "start",
                "watcher",
                "blocked",
                "link",
                "organization",
                "customer",
                "asset",
                "asset.type",
                "hasTests",
                "testResult",
                "testRun",
                "approval",
                "approver",
                "comment",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            all.extend(custom.into_iter().map(|c| taskcraft_tql::quote(&c)));
            all
        }
        "project" => sqlx::query_scalar("SELECT key FROM projects WHERE id = ANY($1) ORDER BY key").bind(&visible).fetch_all(&state.db).await?,
        "status" => {
            sqlx::query_scalar("SELECT DISTINCT name FROM statuses WHERE project_id = ANY($1) ORDER BY name").bind(&visible).fetch_all(&state.db).await?
        }
        "type" | "issuetype" => {
            sqlx::query_scalar("SELECT DISTINCT name FROM issue_types WHERE project_id = ANY($1) ORDER BY name").bind(&visible).fetch_all(&state.db).await?
        }
        "category" | "statuscategory" => vec!["todo".into(), "in_progress".into(), "done".into()],
        "approval" => vec!["pending".into(), "approved".into(), "rejected".into()],
        "customer" => {
            sqlx::query_scalar(
                "SELECT name FROM organizations WHERE workspace_id = $1 AND id IN (SELECT customer_id FROM projects) ORDER BY lower(name) LIMIT 200",
            )
            .bind(user.workspace_id)
            .fetch_all(&state.db)
            .await?
        }
        "organization" => {
            sqlx::query_scalar("SELECT name FROM organizations WHERE workspace_id = $1 ORDER BY lower(name) LIMIT 200")
                .bind(user.workspace_id)
                .fetch_all(&state.db)
                .await?
        }
        "link" | "links" => {
            // keys (either way), then the names that read one way
            let types = crate::links::types(&state.db, user.workspace_id).await?;
            let mut v: Vec<String> = types.iter().map(|t| t.key.clone()).collect();
            for t in &types {
                for n in [&t.outward, &t.inward] {
                    if !v.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                        v.push(n.clone());
                    }
                }
            }
            v
        }
        "resolution" => {
            // each project's list (or the defaults), then what issues actually carry
            let settings: Vec<Value> = sqlx::query_scalar("SELECT settings FROM projects WHERE id = ANY($1)").bind(&visible).fetch_all(&state.db).await?;
            let mut names: Vec<String> = Vec::new();
            for s in &settings {
                for r in crate::workflow::resolutions(s) {
                    if !names.contains(&r) {
                        names.push(r);
                    }
                }
            }
            names
        }
        "priority" => crate::query::PRIORITIES.iter().rev().map(|s| s.to_string()).collect(),
        "assignee" | "reporter" | "watcher" | "creator" => {
            let mut v = vec!["me()".to_string()];
            v.extend(
                sqlx::query_scalar::<_, String>("SELECT name FROM users WHERE workspace_id = $1 AND status = 'active' ORDER BY lower(name)")
                    .bind(user.workspace_id)
                    .fetch_all(&state.db)
                    .await?,
            );
            v
        }
        "labels" | "label" => {
            sqlx::query_scalar(
                "SELECT DISTINCT l.label FROM issue_labels l JOIN issues i ON i.id = l.issue_id WHERE i.project_id = ANY($1) ORDER BY l.label LIMIT 200",
            )
            .bind(&visible)
            .fetch_all(&state.db)
            .await?
        }
        "sprint" => {
            let mut v = vec!["openSprints()".to_string(), "futureSprints()".into(), "closedSprints()".into()];
            v.extend(
                sqlx::query_scalar::<_, String>("SELECT DISTINCT name FROM sprints WHERE project_id = ANY($1) AND state <> 'closed' ORDER BY name")
                    .bind(&visible)
                    .fetch_all(&state.db)
                    .await?,
            );
            v
        }
        "version" | "fixversion" | "release" => {
            let mut v = vec!["unreleasedVersions()".to_string(), "releasedVersions()".into()];
            v.extend(
                sqlx::query_scalar::<_, String>("SELECT DISTINCT name FROM versions WHERE project_id = ANY($1) ORDER BY name")
                    .bind(&visible)
                    .fetch_all(&state.db)
                    .await?,
            );
            v
        }
        "component" => {
            sqlx::query_scalar("SELECT DISTINCT name FROM components WHERE project_id = ANY($1) ORDER BY name").bind(&visible).fetch_all(&state.db).await?
        }
        "security" => {
            sqlx::query_scalar("SELECT DISTINCT name FROM security_levels WHERE project_id = ANY($1) ORDER BY name").bind(&visible).fetch_all(&state.db).await?
        }
        "created" | "updated" | "resolved" | "due" | "start" => {
            ["-1d", "-7d", "-30d", "today()", "startOfWeek()", "endOfWeek()", "startOfMonth()", "endOfMonth()", "now()"].iter().map(|s| s.to_string()).collect()
        }
        "blocked" => vec!["true".into(), "false".into()],
        other => {
            let opts: Vec<Value> = sqlx::query_scalar("SELECT options FROM project_fields WHERE project_id = ANY($1) AND lower(name) = $2")
                .bind(&visible)
                .bind(other)
                .fetch_all(&state.db)
                .await?;
            opts.iter().flat_map(|o| o.as_array().cloned().unwrap_or_default()).filter_map(|o| o["label"].as_str().map(str::to_string)).collect()
        }
    };
    Ok(Json(json!(values.iter().map(|v| if v.ends_with(')') { v.clone() } else { taskcraft_tql::quote(v) }).collect::<Vec<_>>())))
}

/// Everything that happened to an issue (newest last).
pub async fn history(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let (id, _, _) = issue_for(&state, &user, &key, Role::Viewer).await?;
    let rows: Vec<(Uuid, Option<Uuid>, Option<String>, String, Option<String>, Option<Value>, Option<Value>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT e.id, e.actor_id, u.name, e.kind, e.field, e.old_value, e.new_value, e.created_at FROM issue_events e LEFT JOIN users u ON u.id = e.actor_id
          WHERE e.issue_id = $1 ORDER BY e.created_at, e.id LIMIT 1000",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    // restricted comments the caller may not read leave no trace either
    let hidden = super::comments::hidden_comments(&state, &user, &[id]).await?;
    Ok(Json(json!(
        rows.into_iter()
            .filter(|r| !(r.3 == "comment"
                && r.6.as_ref().and_then(|n| n["id"].as_str()).and_then(|c| c.parse::<Uuid>().ok()).is_some_and(|c| hidden.contains(&c))))
            .map(|(id, aid, an, kind, field, old, new, at)| json!({
                "id": id, "actor": aid.map(|a| json!({"id": a, "name": an})), "kind": kind, "field": field, "old": old, "new": new, "at": at
            }))
            .collect::<Vec<_>>()
    )))
}

/// Votes for an issue (`{"voted": true}`) or takes the vote back: anyone who sees it, once.
pub async fn vote(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>, Json(req): Json<Value>) -> ApiResult<StatusCode> {
    crate::features::require(&state, user.workspace_id, "votes").await?;
    let (id, project, _) = issue_for(&state, &user, &key, Role::Viewer).await?;
    if req["voted"].as_bool().unwrap_or(true) {
        sqlx::query("INSERT INTO issue_votes (issue_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(id).bind(user.id).execute(&state.db).await?;
    } else {
        sqlx::query("DELETE FROM issue_votes WHERE issue_id = $1 AND user_id = $2").bind(id).bind(user.id).execute(&state.db).await?;
    }
    events::publish(&state, Event::new(user.workspace_id, "issue").project(project).issue(id, &key.to_uppercase()).actor(user.id)).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn watch(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>, Json(req): Json<Value>) -> ApiResult<StatusCode> {
    let (id, _, _) = issue_for(&state, &user, &key, Role::Viewer).await?;
    let who = req["userId"].as_str().and_then(|s| s.parse::<Uuid>().ok()).unwrap_or(user.id);
    if who != user.id {
        // adding someone else needs edit rights
        issue_for(&state, &user, &key, Role::Member).await?;
    }
    if req["watching"].as_bool().unwrap_or(true) {
        sqlx::query("INSERT INTO issue_watchers (issue_id, user_id) SELECT $1, id FROM users WHERE id = $2 AND workspace_id = $3 ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(who)
            .bind(user.workspace_id)
            .execute(&state.db)
            .await?;
    } else {
        sqlx::query("DELETE FROM issue_watchers WHERE issue_id = $1 AND user_id = $2").bind(id).bind(who).execute(&state.db).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkReq {
    /// a link type's key (read outward: this issue → target), or how the link reads from this
    /// issue: blocks | is blocked by | relates to | duplicates | … | the workspace's own names
    kind: String,
    /// with a key: the other direction (the target → this issue)
    #[serde(default)]
    inward: bool,
    target: String,
}

pub async fn add_link(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(key): Path<String>,
    Json(req): Json<LinkReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let (id, project, _) = issue_for(&state, &user, &key, Role::Member).await?;
    let (target, tproject, _) = issues::resolve(&state, &user, &req.target, false).await?;
    if target == id {
        return Err(ApiError::bad("an issue can't link to itself"));
    }
    let types = crate::links::types(&state.db, user.workspace_id).await?;
    let Some((kind, outward)) = crate::links::resolve(&types, &req.kind, req.inward) else {
        let names: Vec<String> = types.iter().map(|t| if t.symmetric() { t.outward.clone() } else { format!("{} / {}", t.outward, t.inward) }).collect();
        return Err(ApiError::bad(format!("there's no link type {} (link types: {})", req.kind, names.join(", "))));
    };
    let (src, tgt) = if outward { (id, target) } else { (target, id) };
    let kind = kind.as_str();
    let lid = new_id();
    let mut tx = state.db.begin().await?;
    sqlx::query("INSERT INTO issue_links (id, source_id, target_id, kind, created_by) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING")
        .bind(lid)
        .bind(src)
        .bind(tgt)
        .bind(kind)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let tkey: String = sqlx::query_scalar("SELECT p.key || '-' || i.number FROM issues i JOIN projects p ON p.id = i.project_id WHERE i.id = $1")
        .bind(target)
        .fetch_one(&mut *tx)
        .await?;
    let skey: String = sqlx::query_scalar("SELECT p.key || '-' || i.number FROM issues i JOIN projects p ON p.id = i.project_id WHERE i.id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let c = issues::Change { field: "link", old: Value::Null, new: json!({"kind": crate::links::label(&types, kind, src == id), "key": tkey}) };
    issues::record(&mut tx, id, project, Some(user.id), "link", Some(&c)).await?;
    let back = issues::Change { field: "link", old: Value::Null, new: json!({"kind": crate::links::label(&types, kind, src != id), "key": skey}) };
    issues::record(&mut tx, target, tproject, Some(user.id), "link", Some(&back)).await?;
    sqlx::query("UPDATE issues SET updated_at = now() WHERE id = ANY($1)").bind(vec![id, target]).execute(&mut *tx).await?;
    tx.commit().await?;
    for (pid, iid, k) in [(project, id, &skey), (tproject, target, &tkey)] {
        events::publish(&state, Event::new(user.workspace_id, "issue").project(pid).issue(iid, k).actor(user.id)).await;
    }
    Ok((StatusCode::CREATED, Json(json!({"id": lid}))))
}

pub async fn delete_link(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    let row: Option<(Uuid, Uuid)> = sqlx::query_as("SELECT source_id, target_id FROM issue_links WHERE id = $1").bind(id).fetch_optional(&state.db).await?;
    let (src, tgt) = row.ok_or(ApiError::NotFound("link"))?;
    let (_, project, _) = issue_for(&state, &user, &src.to_string(), Role::Member).await?;
    sqlx::query("DELETE FROM issue_links WHERE id = $1").bind(id).execute(&state.db).await?;
    sqlx::query("UPDATE issues SET updated_at = now() WHERE id = ANY($1)").bind(vec![src, tgt]).execute(&state.db).await?;
    events::publish(&state, Event::new(user.workspace_id, "issue").project(project).actor(user.id)).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_web_link(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(key): Path<String>,
    Json(req): Json<Value>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let (id, project, _) = issue_for(&state, &user, &key, Role::Member).await?;
    let url = req["url"].as_str().map(str::trim).unwrap_or("");
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 2000 {
        return Err(ApiError::bad("links need a web address (https://…)"));
    }
    let wiki_base = crate::wikicraft::base_url(&state);
    let is_wiki = wiki_base.as_deref().is_some_and(|b| crate::wikicraft::parse_page_url(b, url).is_some());
    let mut title = req["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    if title.is_none()
        && is_wiki
        && let Some(c) = crate::wikicraft::conn(&state, &user).await
        && let Ok(Some(p)) = crate::wikicraft::lookup(&state, &c, url).await
    {
        title = Some(p.title);
    }
    let lid = new_id();
    let title = title.unwrap_or_else(|| url.to_string());
    let mut tx = state.db.begin().await?;
    sqlx::query("INSERT INTO web_links (id, issue_id, url, title, kind, created_by) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(lid)
        .bind(id)
        .bind(url)
        .bind(&title)
        .bind(if is_wiki { "wiki" } else { "web" })
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let c = issues::Change { field: "webLink", old: Value::Null, new: json!({"url": url, "title": title}) };
    issues::record(&mut tx, id, project, Some(user.id), "link", Some(&c)).await?;
    tx.commit().await?;
    events::publish(&state, Event::new(user.workspace_id, "issue").project(project).actor(user.id)).await;
    Ok((StatusCode::CREATED, Json(json!({"id": lid, "title": title, "kind": if is_wiki { "wiki" } else { "web" }}))))
}

pub async fn delete_web_link(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    let issue: Uuid =
        sqlx::query_scalar("SELECT issue_id FROM web_links WHERE id = $1").bind(id).fetch_optional(&state.db).await?.ok_or(ApiError::NotFound("link"))?;
    let (_, project, _) = issue_for(&state, &user, &issue.to_string(), Role::Member).await?;
    sqlx::query("DELETE FROM web_links WHERE id = $1").bind(id).execute(&state.db).await?;
    events::publish(&state, Event::new(user.workspace_id, "issue").project(project).actor(user.id)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Copies an issue (title, description, fields, labels) and links the copy to the original.
pub async fn clone_issue(State(state): State<AppState>, CurrentUser(user): CurrentUser, Path(key): Path<String>) -> ApiResult<(StatusCode, Json<Summary>)> {
    let (id, project, _) = issue_for(&state, &user, &key, Role::Member).await?;
    let src = issues::summary(&state, issues::load(&state, id).await?);
    let description: Option<Value> = sqlx::query_scalar("SELECT description FROM issues WHERE id = $1").bind(id).fetch_one(&state.db).await?;
    let mut fields = Map::new();
    fields.insert("typeId".into(), json!(src.kind.id));
    fields.insert("priority".into(), json!(src.priority));
    fields.insert("labels".into(), json!(src.labels));
    fields.insert("storyPoints".into(), json!(src.story_points));
    fields.insert("estimateMinutes".into(), json!(src.estimate_minutes));
    if let Some(p) = &src.parent {
        fields.insert("parentId".into(), json!(p.id));
    }
    fields.insert("versionIds".into(), json!(src.versions.iter().map(|v| v.id).collect::<Vec<_>>()));
    fields.insert("affectedVersionIds".into(), json!(src.affected_versions.iter().map(|v| v.id).collect::<Vec<_>>()));
    fields.insert("componentIds".into(), json!(src.components.iter().map(|c| c.id).collect::<Vec<_>>()));
    // a copy of a private issue is just as private
    fields.insert("securityLevelId".into(), json!(src.security.as_ref().map(|l| l.id)));
    if src.custom.as_object().is_some_and(|o| !o.is_empty()) {
        fields.insert("custom".into(), src.custom.clone());
    }
    let copy = issues::create(&state, &Actor::of(&user), NewIssue { project, title: format!("Copy of {}", src.title), description, fields }).await?;
    sqlx::query("INSERT INTO issue_links (id, source_id, target_id, kind, created_by) VALUES ($1, $2, $3, 'clones', $4)")
        .bind(new_id())
        .bind(copy.id)
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok((StatusCode::CREATED, Json(copy)))
}

/// The signed-in person's work: assigned, due soon, reported, recently viewed and watched.
pub async fn my_work(State(state): State<AppState>, CurrentUser(user): CurrentUser) -> ApiResult<Json<Value>> {
    let assigned =
        run_search(&state, &user, "assignee = me() and category != done", None, 200, 0, "i.due_date ASC NULLS LAST, i.priority DESC, i.rank").await?;
    let reported = run_search(&state, &user, "reporter = me() and category != done and assignee != me()", None, 50, 0, "i.updated_at DESC").await?;
    let done = run_search(&state, &user, "assignee = me() and resolved >= -7d", None, 50, 0, "i.resolved_at DESC").await?;
    let watching = run_search(&state, &user, "watcher = me() and updated >= -7d and assignee != me()", None, 30, 0, "i.updated_at DESC").await?;
    let recent_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT r.issue_id FROM recent_issues r JOIN issues i ON i.id = r.issue_id WHERE r.user_id = $1 AND i.deleted_at IS NULL ORDER BY r.viewed_at DESC LIMIT 12",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let mut recent = issues::load_many_for(&state, user.id, &recent_ids).await?;
    let pos: std::collections::HashMap<Uuid, usize> = recent_ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    recent.sort_by_key(|s| pos.get(&s.id).copied().unwrap_or(usize::MAX));
    let logged: Option<i64> =
        sqlx::query_scalar("SELECT sum(minutes) FROM worklogs WHERE user_id = $1 AND work_date >= date_trunc('week', current_date)::date")
            .bind(user.id)
            .fetch_one(&state.db)
            .await?;
    Ok(Json(json!({
        "assigned": assigned.issues, "reported": reported.issues, "doneThisWeek": done.issues, "watching": watching.issues, "recent": recent,
        "loggedThisWeek": logged.unwrap_or(0),
    })))
}

/// Quick search for pickers and the command palette: issues by key or words.
pub async fn quick(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Json<Value>> {
    let text = q.get("q").map(|s| s.trim().to_string()).unwrap_or_default();
    if text.is_empty() {
        return my_recent(&state, &user).await;
    }
    let tql = format!("text ~ {}", taskcraft_tql::quote(&text));
    let r = run_search(&state, &user, &tql, q.get("project").map(String::as_str), 15, 0, "i.updated_at DESC").await?;
    if q.get("highlight").is_some_and(|h| h == "true") {
        return Ok(Json(json!(r.highlighted(&state).await?)));
    }
    Ok(Json(json!(r.issues)))
}

async fn my_recent(state: &AppState, user: &User) -> ApiResult<Json<Value>> {
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT issue_id FROM recent_issues WHERE user_id = $1 ORDER BY viewed_at DESC LIMIT 10").bind(user.id).fetch_all(&state.db).await?;
    let mut list = issues::load_many_for(state, user.id, &ids).await?;
    let pos: std::collections::HashMap<Uuid, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    list.sort_by_key(|s| pos.get(&s.id).copied().unwrap_or(usize::MAX));
    Ok(Json(json!(list)))
}

/// Recent activity in the projects the caller can see (or one project).
pub async fn activity(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Json<Value>> {
    let mut visible = crate::access::visible_projects(&state, &user).await?;
    if let Some(k) = q.get("project").filter(|k| !k.is_empty()) {
        let (p, _) = super::projects::by_key(&state, &user, k, Role::Viewer).await?;
        visible = vec![p.id];
    }
    type Row = (Uuid, Option<Uuid>, Option<String>, String, Option<String>, Option<Value>, Option<Value>, chrono::DateTime<chrono::Utc>, String, String, Uuid);
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT e.id, e.actor_id, u.name, e.kind, e.field, e.old_value, e.new_value, e.created_at, p.key || '-' || i.number, i.title, e.issue_id
               FROM issue_events e JOIN issues i ON i.id = e.issue_id JOIN projects p ON p.id = e.project_id LEFT JOIN users u ON u.id = e.actor_id
              WHERE e.project_id = ANY($1) AND i.deleted_at IS NULL AND (e.field IS NULL OR e.field NOT IN ('description')) AND {}
              ORDER BY e.created_at DESC LIMIT 60",
        crate::access::sees_issue("i", "$2")
    )))
    .bind(&visible)
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let issues: Vec<Uuid> = rows.iter().filter(|r| r.3 == "comment").map(|r| r.10).collect();
    let hidden = super::comments::hidden_comments(&state, &user, &issues).await?;
    Ok(Json(json!(
        rows.into_iter()
            .filter(|r| !(r.3 == "comment" && r.6.as_ref().and_then(|n| n["id"].as_str()).and_then(|c| c.parse::<Uuid>().ok()).is_some_and(|c| hidden.contains(&c))))
            .map(|(id, aid, an, kind, field, old, new, at, key, title, _)| json!({
                "id": id, "actor": aid.map(|a| json!({"id": a, "name": an})), "kind": kind, "field": field, "old": old, "new": new, "at": at, "key": key, "title": title
            }))
            .collect::<Vec<_>>()
    )))
}
