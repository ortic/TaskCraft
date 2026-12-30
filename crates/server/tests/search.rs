//! Search: stemmed words in the workspace's language, and the text inside files on issues.

mod common;

use std::io::Write;

use common::*;
use reqwest::Method;
use reqwest::multipart::{Form, Part};
use serde_json::{Value, json};

async fn keys(c: &reqwest::Client, app: &TestApp, tql: &str) -> Vec<String> {
    let r = c.get(app.url("/search")).query(&[("q", tql)]).send().await.unwrap();
    assert!(r.status().is_success(), "{tql}: {}", r.text().await.unwrap());
    let v: Value = r.json().await.unwrap();
    let mut keys: Vec<String> = v["issues"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect();
    keys.sort();
    keys
}

/// Waits (up to ten seconds) until a search finds something: files are read in the background.
async fn eventually(c: &reqwest::Client, app: &TestApp, tql: &str) -> Vec<String> {
    for _ in 0..50 {
        let found = keys(c, app, tql).await;
        if !found.is_empty() {
            return found;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    vec![]
}

fn docx(text: &str) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut out);
    z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    write!(z, r#"<w:document xmlns:w="w"><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    z.finish().unwrap();
    out.into_inner()
}

#[tokio::test]
async fn stems_and_files() {
    let app = spawn().await;
    let c = app.setup(false).await;
    post(&c, app.url("/projects"), json!({"key": "SRC", "name": "Search", "template": "kanban"})).await;
    for title in ["Running reports takes long", "Report export", "Die Häuser am See"] {
        post(&c, app.url("/issues"), json!({"projectKey": "SRC", "title": title})).await;
    }
    // English by default: "runs" finds "running" by its stem, prefixes still work
    assert_eq!(keys(&c, &app, "text ~ runs").await, ["SRC-1"]);
    assert_eq!(keys(&c, &app, "text ~ repo").await, ["SRC-1", "SRC-2"]);
    assert_eq!(keys(&c, &app, "text ~ Haus").await, Vec::<String>::new());

    // German: "Haus" finds "Häuser" once the issues are indexed again (in the background)
    assert!(send(&c, Method::PUT, app.url("/admin/workspace"), json!({"defaultLanguage": "de"})).await.0 < 300);
    assert_eq!(eventually(&c, &app, "text ~ Haus").await, ["SRC-3"]);
    // The informal interface uses the same stemmer, including for new issues and files.
    assert!(send(&c, Method::PUT, app.url("/admin/workspace"), json!({"defaultLanguage": "de-x-du"})).await.0 < 300);
    // new issues take the workspace's language
    post(&c, app.url("/issues"), json!({"projectKey": "SRC", "title": "Neue Rechnungen"})).await;
    assert_eq!(keys(&c, &app, "text ~ Rechnung").await, ["SRC-4"]);

    // Russian: "задачи" finds "задача" by its stem (neither is a prefix of the other)
    assert!(send(&c, Method::PUT, app.url("/admin/workspace"), json!({"defaultLanguage": "ru"})).await.0 < 300);
    post(&c, app.url("/issues"), json!({"projectKey": "SRC", "title": "Новая задача"})).await;
    assert_eq!(keys(&c, &app, "text ~ задачи").await, ["SRC-5"]);
    assert!(send(&c, Method::PUT, app.url("/admin/workspace"), json!({"defaultLanguage": "de"})).await.0 < 300);
    assert_eq!(eventually(&c, &app, "text ~ Rechnung").await, ["SRC-4"]);

    // the text inside a file finds its issue, and so does the file's name
    let form = Form::new().part("file", Part::bytes(docx("Quartalsprognose und Garantiefall")).file_name("Bericht.docx"));
    let r = c.post(app.url("/issues/SRC-2/attachments")).multipart(form).send().await.unwrap();
    assert_eq!(r.status(), 201);
    assert_eq!(eventually(&c, &app, "text ~ Garantiefall").await, ["SRC-2"]);
    assert_eq!(keys(&c, &app, "text ~ bericht").await, ["SRC-2"]);
    let state: (Option<String>, String) = sqlx::query_as("SELECT text_content, search_lang::text FROM attachments").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(state, (Some("Quartalsprognose und Garantiefall".into()), "german".into()));
    // files that can't be read count as read (no retries)
    let form = Form::new().part("file", Part::bytes(b"\x89PNG\r\n\x1a\n....".to_vec()).file_name("shot.png"));
    assert_eq!(c.post(app.url("/issues/SRC-1/attachments")).multipart(form).send().await.unwrap().status(), 201);
    for _ in 0..50 {
        let unread: i64 = sqlx::query_scalar("SELECT count(*) FROM attachments WHERE text_content IS NULL").fetch_one(&app.state.db).await.unwrap();
        if unread == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert!(!taskcraft::extract::index_one(&app.state, None).await.unwrap(), "nothing left to read");

    // files that came in otherwise (imports, a restored backup) are read by the minute's tick
    sqlx::query("UPDATE attachments SET text_content = NULL").execute(&app.state.db).await.unwrap();
    assert_eq!(taskcraft::extract::index_pending(&app.state).await.unwrap(), 2);
    assert_eq!(keys(&c, &app, "text ~ Quartalsprognose").await, ["SRC-2"]);
}

/// The highlights of a search by issue key: the title and the excerpt with `[found]` words.
async fn highlights(c: &reqwest::Client, url: String, q: &str) -> Vec<(String, String, String)> {
    let r = c.get(url).query(&[("q", q), ("highlight", "true")]).send().await.unwrap();
    assert!(r.status().is_success(), "{q}: {}", r.text().await.unwrap());
    let v: Value = r.json().await.unwrap();
    let show = |parts: &Value| -> String {
        let parts = parts.as_array().into_iter().flatten();
        parts.map(|p| if p["hit"] == true { format!("[{}]", p["text"].as_str().unwrap()) } else { p["text"].as_str().unwrap().into() }).collect()
    };
    let mut out: Vec<_> = v
        .get("issues")
        .unwrap_or(&v)
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            let h = &i["highlight"];
            let e = &h["excerpt"];
            let place = [e["in"].as_str(), e["file"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" ");
            (i["key"].as_str().unwrap().to_string(), show(&h["title"]), if e.is_null() { String::new() } else { format!("{place}: {}", show(&e["parts"])) })
        })
        .collect();
    out.sort();
    out
}

fn row(key: &str, title: &str, excerpt: &str) -> (String, String, String) {
    (key.into(), title.into(), excerpt.into())
}

#[tokio::test]
async fn highlighted_matches() {
    let app = spawn().await;
    let c = app.setup(false).await;
    post(&c, app.url("/projects"), json!({"key": "HIT", "name": "Hits", "template": "kanban"})).await;
    let text = |t: &str| json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": t}]}]});
    let error = "We encountered an error while establishing the database connection during the deployment.";
    post(&c, app.url("/issues"), json!({"projectKey": "HIT", "title": "Database <b>configuration</b>", "description": text(error)})).await;
    post(&c, app.url("/issues"), json!({"projectKey": "HIT", "title": "Send invoices"})).await;
    let search = || app.url("/search");

    // words, in the title and in the description, also from the command palette
    let expected = row(
        "HIT-1",
        "[Database] <b>configuration</b>",
        "description: We encountered an error while establishing the [database] [connection] during the deployment.",
    );
    assert_eq!(highlights(&c, search(), "database connection").await, std::slice::from_ref(&expected));
    assert_eq!(highlights(&c, app.url("/quick"), "the database connection").await, [expected]);
    // by stem, by the start of a word, in the middle of one (titles)
    assert_eq!(highlights(&c, search(), "text ~ invoicing").await, [row("HIT-2", "Send [invoices]", "")]);
    assert_eq!(highlights(&c, search(), "text ~ inv").await, [row("HIT-2", "Send [invoices]", "")]);
    assert_eq!(highlights(&c, search(), "text ~ voice").await, [row("HIT-2", "Send in[voice]s", "")]);
    // the fields a query names only; nothing for conditions that exclude or aren't about texts
    assert_eq!(highlights(&c, search(), "title ~ database").await, [row("HIT-1", "[Database] <b>configuration</b>", "")]);
    assert_eq!(highlights(&c, search(), "not text ~ database").await, [row("HIT-2", "", "")]);
    assert_eq!(highlights(&c, search(), "project = HIT and title ~ send").await, [row("HIT-2", "[Send] invoices", "")]);

    // comments
    post(&c, app.url("/issues/HIT-2/comments"), json!({"body": text("Customers wait for the reminder")})).await;
    assert_eq!(highlights(&c, search(), "comment ~ \"the remind\"").await, [row("HIT-2", "", "comment: Customers wait for [the remind]er")]);

    // files: the text inside, or only the name
    let form = Form::new().part("file", Part::bytes(docx("Quarterly forecast and warranty claims")).file_name("Report.docx"));
    assert_eq!(c.post(app.url("/issues/HIT-2/attachments")).multipart(form).send().await.unwrap().status(), 201);
    assert_eq!(eventually(&c, &app, "text ~ warranty").await, ["HIT-2"]);
    assert_eq!(highlights(&c, search(), "text ~ \"warranties\"").await, [row("HIT-2", "", "file Report.docx: Quarterly forecast and [warranty] claims")]);
    assert_eq!(highlights(&c, search(), "text ~ report").await, [row("HIT-2", "", "fileName Report.docx: [Report].docx")]);

    // only when asked for
    let v: Value = c.get(search()).query(&[("q", "database")]).send().await.unwrap().json().await.unwrap();
    assert!(v["issues"][0].get("highlight").is_none(), "{v}");
}

#[tokio::test]
async fn restricted_comments_are_not_quoted() {
    let app = spawn().await;
    let c = app.setup(false).await;
    post(&c, app.url("/projects"), json!({"key": "HID", "name": "Hidden", "template": "kanban"})).await;
    post(&c, app.url("/issues"), json!({"projectKey": "HID", "title": "Contract"})).await;
    let text = |t: &str| json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": t}]}]});
    post(&c, app.url("/issues/HID-1/comments"), json!({"body": text("The price is fine")})).await;
    post(&c, app.url("/issues/HID-1/comments"), json!({"body": text("The secret price is 900")})).await;
    // a later comment, restricted and by someone else: the older one is quoted
    sqlx::query("UPDATE comments SET visibility = 'admins', author_id = NULL WHERE body_text LIKE '%secret%'").execute(&app.state.db).await.unwrap();
    assert_eq!(highlights(&c, app.url("/search"), "comment ~ price").await, [row("HID-1", "", "comment: The [price] is fine")]);
}
