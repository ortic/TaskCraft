//! Why an issue matched a search: its title with the found words marked, and a short excerpt of
//! the description, comment or file they were found in.
//!
//! Follows how `query.rs` searches: bare words and `text ~` find the start of a word or its stem
//! in the workspace's language; `title ~`, `description ~` and `comment ~` find the text as it is.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde::Serialize;
use sqlx::{Postgres, QueryBuilder};
use taskcraft_tql::{Expr, Op, Query, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::error::ApiResult;
use crate::issues::Summary;
use crate::query::{Ctx, like, push_tsquery, words};

/// About how many characters an excerpt has, and how many of them come before the first match.
const EXCERPT: usize = 180;
const LEAD: usize = 50;
/// Files whose text is loaded at a time (each up to `extract::MAX_CHARS`).
const FILES_AT_ONCE: usize = 20;

/// A piece of text, found by the search (`hit`) or around it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    pub text: String,
    pub hit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Description,
    Comment,
    /// the text inside a file
    File,
    /// only the file's name matched
    FileName,
}

#[derive(Debug, Clone, Serialize)]
pub struct Excerpt {
    #[serde(rename = "in")]
    pub source: Source,
    /// the file's name (`File`, `FileName`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Highlight {
    /// the whole title in parts, when something in it matched
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<Vec<Part>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<Excerpt>,
}

/// What a query looks for in texts (conditions under NOT don't explain a match).
#[derive(Debug, Default, PartialEq)]
struct Terms {
    text: Vec<String>,
    title: Vec<String>,
    description: Vec<String>,
    comment: Vec<String>,
}

impl Terms {
    fn of(q: &Query) -> Terms {
        let mut t = Terms::default();
        if let Some(f) = &q.filter {
            t.collect(f);
        }
        t
    }

    fn collect(&mut self, e: &Expr) {
        match e {
            Expr::And { items } | Expr::Or { items } => items.iter().for_each(|i| self.collect(i)),
            Expr::Text { text } => self.text.push(text.clone()),
            Expr::Compare { field, op: Op::Contains | Op::Eq, value } => self.add(field, std::slice::from_ref(value)),
            Expr::In { field, values, negated: false } => self.add(field, values),
            _ => {}
        }
    }

    fn add(&mut self, field: &str, values: &[Value]) {
        let list = match field.to_lowercase().as_str() {
            "text" => &mut self.text,
            "title" | "summary" => &mut self.title,
            "description" => &mut self.description,
            "comment" | "comments" => &mut self.comment,
            _ => return,
        };
        let text = values.iter().filter_map(Value::as_text).collect::<Vec<_>>().join(" ");
        if !text.trim().is_empty() {
            list.push(text);
        }
    }

    fn is_empty(&self) -> bool {
        *self == Terms::default()
    }
}

/// Lower case, one character for one, so positions stay those of the original.
fn fold(text: &str) -> Vec<char> {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

/// Where the words of a (folded) text are.
fn tokens(folded: &[char]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in folded.iter().chain([&' ']).enumerate() {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(s..i);
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// The words searched for, and the words of the texts at hand that share a stem with one.
struct Matcher {
    words: Vec<Vec<char>>,
    /// word in a text → which of `words`
    stems: HashMap<Vec<char>, Vec<usize>>,
}

/// A match: where it is and which of the searched words or phrases it is.
type Hit = (Range<usize>, usize);

impl Matcher {
    async fn new(state: &AppState, lang: &str, searched: &[String], texts: &[&str]) -> ApiResult<Matcher> {
        let words: Vec<Vec<char>> = searched.iter().map(|w| fold(w)).collect();
        if words.is_empty() {
            return Ok(Matcher { words, stems: HashMap::new() });
        }
        // Postgres knows the stems; it's asked about words that could share one only: those with
        // the same first letter, leaving umlauts and accents to it ("Äpfel" and "Apfel")
        let mut ask: HashSet<String> = HashSet::new();
        for text in texts {
            let folded = fold(text);
            for r in tokens(&folded) {
                let token = &folded[r];
                let possible = words.iter().any(|w| !token.starts_with(w) && (token[0] == w[0] || !token[0].is_ascii() || !w[0].is_ascii()));
                if possible && token.len() <= 100 {
                    ask.insert(token.iter().collect());
                }
            }
        }
        let mut stems: HashMap<Vec<char>, Vec<usize>> = HashMap::new();
        if !ask.is_empty() {
            let rows: Vec<(String, i64)> = sqlx::query_as(
                "SELECT t.word, q.n FROM unnest($1::text[]) t(word)
                 JOIN (SELECT n, plainto_tsquery($3::regconfig, word) AS query FROM unnest($2::text[]) WITH ORDINALITY u(word, n)) q
                   ON to_tsvector($3::regconfig, t.word) @@ q.query",
            )
            .bind(ask.into_iter().collect::<Vec<_>>())
            .bind(searched)
            .bind(lang)
            .fetch_all(&state.db)
            .await?;
            for (word, n) in rows {
                stems.entry(word.chars().collect()).or_default().push(n as usize - 1);
            }
        }
        Ok(Matcher { words, stems })
    }

    fn hits(&self, folded: &[char]) -> Vec<Hit> {
        let mut out = Vec::new();
        for r in tokens(folded) {
            let token = &folded[r.clone()];
            for (n, w) in self.words.iter().enumerate() {
                if token.starts_with(w) || self.stems.get(token).is_some_and(|s| s.contains(&n)) {
                    out.push((r.clone(), n));
                }
            }
        }
        out
    }

    /// Whether the hits have every word searched for.
    fn all(&self, hits: &[Hit]) -> bool {
        (0..self.words.len()).all(|n| hits.iter().any(|h| h.1 == n))
    }
}

/// Where phrases are, as they are (ILIKE); numbered from `first`.
fn phrases(folded: &[char], phrases: &[String], first: usize) -> Vec<Hit> {
    let mut out = Vec::new();
    for (n, p) in phrases.iter().enumerate() {
        let p = fold(p);
        let mut at = 0;
        while !p.is_empty() && at + p.len() <= folded.len() {
            if folded[at..].starts_with(&p) {
                out.push((at..at + p.len(), first + n));
                at += p.len();
            } else {
                at += 1;
            }
        }
    }
    out
}

/// `text[within]` in parts; overlapping hits become one.
fn parts(text: &[char], within: Range<usize>, hits: &[Hit]) -> Vec<Part> {
    let mut marked = vec![false; within.len()];
    for (r, _) in hits {
        for i in r.start.max(within.start)..r.end.min(within.end) {
            marked[i - within.start] = true;
        }
    }
    let mut out: Vec<Part> = Vec::new();
    for (c, hit) in text[within].iter().zip(marked) {
        match out.last_mut() {
            Some(p) if p.hit == hit => p.text.push(*c),
            _ => out.push(Part { text: c.to_string(), hit }),
        }
    }
    out
}

/// The stretch of a text with the most of what was searched for, cut between words.
fn excerpt(text: &[char], hits: &[Hit]) -> Option<Vec<Part>> {
    let mut hits = hits.to_vec();
    hits.sort_by_key(|h| (h.0.start, h.0.end));
    let mut best: Option<(usize, usize, usize)> = None;
    for (i, (r, _)) in hits.iter().enumerate() {
        let near = hits[i..].iter().take_while(|h| h.0.end <= r.start + EXCERPT - LEAD);
        let (mut found, mut count) = (HashSet::new(), 0);
        for h in near {
            found.insert(h.1);
            count += 1;
        }
        if best.is_none_or(|b| (found.len(), count) > (b.0, b.1)) {
            best = Some((found.len(), count, i));
        }
    }
    let first = hits[best?.2].0.clone();
    let mut start = first.start.saturating_sub(LEAD);
    if start > 0 {
        // not in the middle of a word
        start = (start..first.start).find(|i| text[i - 1].is_whitespace()).unwrap_or(first.start);
    }
    let mut end = (start + EXCERPT).max(first.end).min(text.len());
    if end < text.len() {
        end = (first.end..=end).rev().find(|i| text[*i].is_whitespace()).unwrap_or(end);
    }
    let mut out = parts(text, start..end, &hits);
    if start > 0 {
        edge(&mut out, 0);
    }
    if end < text.len() {
        let last = out.len();
        edge(&mut out, last);
    }
    Some(out)
}

/// An ellipsis at the start (0) or the end of an excerpt.
fn edge(parts: &mut Vec<Part>, at: usize) {
    parts.insert(at, Part { text: "…".into(), hit: false });
    // one part with the plain text next to it
    let i = at.saturating_sub(1);
    if i + 1 < parts.len() && !parts[i].hit && !parts[i + 1].hit {
        let next = parts.remove(i + 1);
        parts[i].text.push_str(&next.text);
    }
}

/// On one line.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Why each of `issues` (found by `q`, visible to the caller) matched, by issue id.
pub async fn highlights(state: &AppState, ctx: &Ctx, q: &Query, issues: &[Summary]) -> ApiResult<HashMap<Uuid, Highlight>> {
    let terms = Terms::of(q);
    let mut out: HashMap<Uuid, Highlight> = HashMap::new();
    if terms.is_empty() || issues.is_empty() {
        return Ok(out);
    }
    let mut searched: Vec<String> = Vec::new();
    for w in terms.text.iter().flat_map(|t| words(t)) {
        if !searched.contains(&w) {
            searched.push(w);
        }
    }
    // "the" and the like are marked only when nothing else was searched for
    if searched.len() > 1 {
        let real: Vec<String> = sqlx::query_scalar(
            "SELECT word FROM unnest($1::text[]) WITH ORDINALITY u(word, n) WHERE numnode(plainto_tsquery($2::regconfig, word)) > 0 ORDER BY n",
        )
        .bind(&searched)
        .bind(&ctx.lang)
        .fetch_all(&state.db)
        .await?;
        if !real.is_empty() {
            searched = real;
        }
    }

    let ids: Vec<Uuid> = issues.iter().map(|i| i.id).collect();
    let mut descriptions: HashMap<Uuid, String> = HashMap::new();
    if !searched.is_empty() || !terms.description.is_empty() {
        let rows: Vec<(Uuid, String)> =
            sqlx::query_as("SELECT id, description_text FROM issues WHERE id = ANY($1) AND description_text <> ''").bind(&ids).fetch_all(&state.db).await?;
        descriptions = rows.into_iter().map(|(id, d)| (id, squeeze(&d))).collect();
    }
    let texts: Vec<&str> = issues.iter().map(|i| i.title.as_str()).chain(descriptions.values().map(String::as_str)).collect();
    let matcher = Matcher::new(state, &ctx.lang, &searched, &texts).await?;
    let title_phrases: Vec<String> = terms.title.iter().chain(&terms.text).cloned().collect();
    // found neither by title nor description: by a file, then
    let mut in_files: Vec<Uuid> = Vec::new();
    for i in issues {
        let h = out.entry(i.id).or_default();
        let folded = fold(&i.title);
        let mut found = matcher.hits(&folded);
        let whole = phrases(&folded, &title_phrases, searched.len());
        let by_phrase = whole.iter().any(|w| w.1 >= searched.len() + terms.title.len());
        let mut in_title = found.clone();
        in_title.extend(whole);
        if !in_title.is_empty() {
            let title: Vec<char> = i.title.chars().collect();
            h.title = Some(parts(&title, 0..title.len(), &in_title));
        }
        if let Some(d) = descriptions.get(&i.id) {
            let folded = fold(d);
            let mut hits = matcher.hits(&folded);
            found.extend(hits.iter().cloned());
            hits.extend(phrases(&folded, &terms.description, searched.len()));
            let text: Vec<char> = d.chars().collect();
            h.excerpt = excerpt(&text, &hits).map(|parts| Excerpt { source: Source::Description, file: None, parts });
        }
        if !terms.text.is_empty() && !by_phrase && (searched.is_empty() || !matcher.all(&found)) {
            in_files.push(i.id);
        }
    }
    if !terms.comment.is_empty() {
        comments(state, ctx, &terms.comment, &ids, &mut out).await?;
    }
    for some in in_files.chunks(FILES_AT_ONCE) {
        files(state, ctx, &terms.text, &searched, some, &mut out).await?;
    }
    out.retain(|_, h| h.title.is_some() || h.excerpt.is_some());
    Ok(out)
}

/// Excerpts of the latest matching comment of each issue (`comment ~`).
async fn comments(state: &AppState, ctx: &Ctx, searched: &[String], ids: &[Uuid], out: &mut HashMap<Uuid, Highlight>) -> ApiResult<()> {
    let patterns: Vec<String> = searched.iter().map(|t| like(t)).collect();
    // the same comments as in the search: restricted ones for their authors only
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (issue_id) issue_id, body_text FROM comments
         WHERE issue_id = ANY($1) AND (visibility IS NULL OR author_id = $2) AND body_text ILIKE ANY($3)
         ORDER BY issue_id, created_at DESC",
    )
    .bind(ids)
    .bind(ctx.user)
    .bind(patterns)
    .fetch_all(&state.db)
    .await?;
    for (id, body) in rows {
        let body = squeeze(&body);
        let hits = phrases(&fold(&body), searched, 0);
        if let Some(parts) = excerpt(&body.chars().collect::<Vec<_>>(), &hits) {
            out.entry(id).or_default().excerpt = Some(Excerpt { source: Source::Comment, file: None, parts });
        }
    }
    Ok(())
}

/// Excerpts of a matching file of each issue: the text inside it, else its name.
async fn files(state: &AppState, ctx: &Ctx, texts: &[String], searched: &[String], ids: &[Uuid], out: &mut HashMap<Uuid, Highlight>) -> ApiResult<()> {
    let mut qb: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT DISTINCT ON (f.issue_id) f.issue_id, f.name, CASE WHEN f.inside THEN f.text_content END FROM (SELECT a.*, (false");
    for t in texts {
        let w = words(t);
        if !w.is_empty() {
            qb.push(" OR a.search @@ ");
            push_tsquery(&mut qb, ctx, &w);
        }
    }
    qb.push(") IS TRUE AS inside, a.name ILIKE ANY(");
    qb.push_bind(texts.iter().map(|t| like(t)).collect::<Vec<_>>());
    qb.push(") AS named FROM attachments a WHERE a.issue_id = ANY(");
    qb.push_bind(ids.to_vec());
    qb.push(")) f WHERE f.inside OR f.named ORDER BY f.issue_id, f.inside DESC, f.created_at DESC");
    let rows: Vec<(Uuid, String, Option<String>)> = qb.build_query_as().fetch_all(&state.db).await?;
    let rows: Vec<(Uuid, String, Option<String>)> = rows.into_iter().map(|(id, name, text)| (id, name, text.map(|t| squeeze(&t)))).collect();
    let contents: Vec<&str> = rows.iter().filter_map(|r| r.2.as_deref()).collect();
    let matcher = Matcher::new(state, &ctx.lang, searched, &contents).await?;
    for (id, name, text) in &rows {
        let inside = text.as_deref().and_then(|t| excerpt(&t.chars().collect::<Vec<_>>(), &matcher.hits(&fold(t))));
        let (source, parts) = match inside {
            Some(parts) => (Source::File, parts),
            None => {
                let chars: Vec<char> = name.chars().collect();
                (Source::FileName, parts(&chars, 0..chars.len(), &phrases(&fold(name), texts, 0)))
            }
        };
        out.entry(*id).or_default().excerpt = Some(Excerpt { source, file: Some(name.clone()), parts });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(parts: &[Part]) -> String {
        parts.iter().map(|p| if p.hit { format!("[{}]", p.text) } else { p.text.clone() }).collect()
    }

    fn matcher(words: &[&str]) -> Matcher {
        Matcher { words: words.iter().map(|w| fold(w)).collect(), stems: HashMap::new() }
    }

    fn cut(text: &str, words: &[&str]) -> Option<String> {
        excerpt(&text.chars().collect::<Vec<_>>(), &matcher(words).hits(&fold(text))).map(|p| show(&p))
    }

    #[test]
    fn terms_of_a_query() {
        let t =
            Terms::of(&taskcraft_tql::parse("login (title ~ cart or comment ~ \"as is\") and not text ~ old and description !~ x and status = Done").unwrap());
        assert_eq!(t, Terms { text: vec!["login".into()], title: vec!["cart".into()], description: vec![], comment: vec!["as is".into()] });
        assert!(Terms::of(&taskcraft_tql::parse("status = Done").unwrap()).is_empty());
    }

    #[test]
    fn marks_words() {
        assert_eq!(cut("Log in: the LOGIN, not a catalog", &["log"]).unwrap(), "[Log] in: the [LOGIN], not a catalog");
        assert_eq!(cut("ÄRGER İm Büro", &["büro", "ärger"]).unwrap(), "[ÄRGER] İm [Büro]");
        assert_eq!(cut("nothing here", &["log"]), None);
        assert_eq!(cut("", &["log"]), None);
        // text that looks like markup stays text
        assert_eq!(cut("<b>log</b>", &["log"]).unwrap(), "<b>[log]</b>");
    }

    #[test]
    fn marks_phrases() {
        let text = "50% off, 50% OFF";
        let hits = phrases(&fold(text), &["50% off".into(), "off, 5".into()], 0);
        assert_eq!(show(&parts(&text.chars().collect::<Vec<_>>(), 0..16, &hits)), "[50% off, 50% OFF]");
        assert!(phrases(&fold("a"), &["".into(), "abc".into()], 0).is_empty());
    }

    #[test]
    fn cuts_where_most_is_found() {
        let filler = "lorem ipsum dolor sit amet ".repeat(20);
        let text = format!("The database is slow. {filler}we lost the database connection during the deployment {filler}");
        let e = cut(&text, &["database", "connection"]).unwrap();
        assert!(e.contains("we lost the [database] [connection] during"), "{e}");
        assert!(e.starts_with('…') && e.ends_with('…'), "{e}");
        assert!(e.chars().count() <= EXCERPT + 6, "{e}");
        assert!(["lorem", "ipsum", "dolor", "sit", "amet"].iter().any(|w| e[3..].starts_with(w)), "cut between words: {e}");
        // a word longer than an excerpt is shown whole
        let long = "x".repeat(400);
        assert_eq!(cut(&format!("a {long} b"), &["xx"]).unwrap(), format!("a [{long}]…"));
    }
}
