use acloud_base::secret::unix_now;
use acloud_base::{Result, Tx};
use sqlx::PgConnection;

use crate::outbox::queue_text;
use crate::text::{chunks, detect, digest};
use crate::{Kind, Ref};

const UPSERT_DOC: &str = "INSERT INTO search_doc
        (kind, ref_id, title, path, author_id, modified_at, locators, lang, title_tsv, indexed_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
        to_tsvector('search_german', $3) || to_tsvector('search_english', $3)
            || to_tsvector('search_simple', $3), $9)
    ON CONFLICT (kind, ref_id) DO UPDATE SET
        title = EXCLUDED.title, path = EXCLUDED.path, author_id = EXCLUDED.author_id,
        modified_at = EXCLUDED.modified_at, locators = EXCLUDED.locators, lang = EXCLUDED.lang,
        title_tsv = EXCLUDED.title_tsv, indexed_at = EXCLUDED.indexed_at
    RETURNING id, content_key";
const MOVE_CHUNKS: &str =
    "UPDATE search_chunk SET locators = $2 WHERE doc_id = $1 AND locators <> $2";
const MOVE_VECTORS: &str = "UPDATE search_chunk_vec v SET locators = $2 FROM search_chunk c
    WHERE v.chunk_id = c.id AND c.doc_id = $1 AND v.locators <> $2";
const DROP_CHUNKS: &str = "DELETE FROM search_chunk WHERE doc_id = $1
    AND (seq, hash) NOT IN (SELECT * FROM unnest($2::int[], $3::text[]))";
const INSERT_CHUNKS: &str = "INSERT INTO search_chunk (doc_id, kind, seq, lang, body, tsv, locators, hash)
    SELECT $1, $2, u.seq, u.lang, u.body,
        CASE u.lang WHEN 'german' THEN to_tsvector('search_german', u.body)
                    WHEN 'english' THEN to_tsvector('search_english', u.body)
                    ELSE to_tsvector('search_german', u.body) || to_tsvector('search_english', u.body) END,
        $3, u.hash
    FROM unnest($4::int[], $5::text[], $6::text[], $7::text[]) AS u(seq, lang, body, hash)
    ON CONFLICT (doc_id, seq) DO NOTHING";
const FORGET: &str =
    "DELETE FROM search_doc d USING unnest($1::smallint[], $2::bigint[]) AS gone(kind, id)
    WHERE d.kind = gone.kind AND d.ref_id = gone.id";
const PLACED: &str =
    "SELECT id, locators FROM search_doc WHERE kind = $1 AND ref_id = $2 FOR UPDATE";
const READ: &str = "UPDATE search_doc SET content_key = $2 WHERE id = $1";
const HAS_VECTORS: &str = "SELECT to_regclass('search_chunk_vec') IS NOT NULL";
const UPDATE_VECTORS: &str = "DO $$ BEGIN
    IF EXISTS (SELECT 1 FROM pg_available_extensions
               WHERE name = 'vector' AND installed_version <> default_version) THEN
        ALTER EXTENSION vector UPDATE;
    END IF;
END $$";
const MATCHED_WORDS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub of: Ref,
    pub title: String,
    pub path: String,
    pub author: Option<i64>,
    pub modified_at: i64,
    pub places: Vec<i64>,
    pub body: Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Given(String),
    Later { key: String },
    Unchanged,
}

struct Placed<'a> {
    doc: i64,
    kind: Kind,
    places: &'a [i64],
}

pub fn matching(words: &str) -> String {
    let parts: Vec<String> = words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(MATCHED_WORDS)
        .map(|word| format!("{}:*", word.to_lowercase()))
        .collect();
    parts.join(" & ")
}

pub async fn put(tx: &mut Tx, docs: &[Doc]) -> Result<()> {
    for doc in docs {
        if write(tx, doc).await?.is_some() {
            queue_text(tx, doc.of).await?;
        }
    }
    Ok(())
}

pub async fn forget(tx: &mut Tx, refs: &[Ref]) -> Result<()> {
    if refs.is_empty() {
        return Ok(());
    }
    let (kinds, ids) = columns(refs);
    sqlx::query(FORGET)
        .bind(kinds)
        .bind(ids)
        .execute(tx.conn().await?)
        .await?;
    Ok(())
}

pub fn columns(refs: &[Ref]) -> (Vec<i16>, Vec<i64>) {
    refs.iter().map(|of| (of.kind.code(), of.id)).unzip()
}

pub async fn write(tx: &mut Tx, doc: &Doc) -> Result<Option<String>> {
    let c = tx.conn().await?;
    let (id, read): (i64, Option<String>) = sqlx::query_as(UPSERT_DOC)
        .bind(doc.of.kind.code())
        .bind(doc.of.id)
        .bind(&doc.title)
        .bind(&doc.path)
        .bind(doc.author)
        .bind(doc.modified_at)
        .bind(&doc.places)
        .bind(detect(&doc.title).name())
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    move_parts(c, id, &doc.places).await?;
    match &doc.body {
        Body::Unchanged => Ok(None),
        Body::Later { key } => Ok((read.as_ref() != Some(key)).then(|| key.clone())),
        Body::Given(text) => {
            let placed = Placed {
                doc: id,
                kind: doc.of.kind,
                places: &doc.places,
            };
            let mut bodies = chunks(text);
            if bodies.is_empty() {
                bodies.push(doc.title.clone());
            }
            replace_chunks(c, &placed, &bodies).await?;
            Ok(None)
        }
    }
}

pub async fn write_text(tx: &mut Tx, of: Ref, key: &str, text: &str) -> Result<()> {
    let c = tx.conn().await?;
    let found: Option<(i64, Vec<i64>)> = sqlx::query_as(PLACED)
        .bind(of.kind.code())
        .bind(of.id)
        .fetch_optional(&mut *c)
        .await?;
    let Some((doc, places)) = found else {
        return Ok(());
    };
    let placed = Placed {
        doc,
        kind: of.kind,
        places: &places,
    };
    replace_chunks(c, &placed, &chunks(text)).await?;
    sqlx::query(READ).bind(doc).bind(key).execute(c).await?;
    Ok(())
}

pub async fn has_vectors(c: &mut PgConnection) -> Result<bool> {
    Ok(sqlx::query_scalar(HAS_VECTORS).fetch_one(c).await?)
}

pub async fn update_vectors(c: &mut PgConnection) -> Result<()> {
    sqlx::query(UPDATE_VECTORS).execute(c).await?;
    Ok(())
}

async fn move_parts(c: &mut PgConnection, doc: i64, places: &[i64]) -> Result<()> {
    sqlx::query(MOVE_CHUNKS)
        .bind(doc)
        .bind(places)
        .execute(&mut *c)
        .await?;
    if has_vectors(c).await? {
        sqlx::query(MOVE_VECTORS)
            .bind(doc)
            .bind(places)
            .execute(c)
            .await?;
    }
    Ok(())
}

async fn replace_chunks(
    c: &mut PgConnection,
    placed: &Placed<'_>,
    bodies: &[String],
) -> Result<()> {
    let seqs: Vec<i32> = (0..).take(bodies.len()).collect();
    let langs: Vec<&str> = bodies.iter().map(|body| detect(body).name()).collect();
    let hashes: Vec<String> = bodies.iter().map(|body| digest(body)).collect();
    sqlx::query(DROP_CHUNKS)
        .bind(placed.doc)
        .bind(&seqs)
        .bind(&hashes)
        .execute(&mut *c)
        .await?;
    sqlx::query(INSERT_CHUNKS)
        .bind(placed.doc)
        .bind(placed.kind.code())
        .bind(placed.places)
        .bind(&seqs)
        .bind(&langs)
        .bind(bodies)
        .bind(&hashes)
        .execute(c)
        .await?;
    Ok(())
}
