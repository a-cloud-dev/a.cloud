use sqlx::PgConnection;

use super::text::{detect, digest};
use super::{Kind, Search};
use crate::Result;
use crate::secret::unix_now;

#[derive(Clone, Debug)]
pub struct NewDoc {
    pub kind: Kind,
    pub ref_id: i64,
    pub title: String,
    pub path: String,
    pub author_id: Option<i64>,
    pub modified_at: i64,
    pub locators: Vec<i64>,
}

const UPSERT_DOC: &str = "INSERT INTO search_doc
        (kind, ref_id, title, path, author_id, modified_at, locators, lang, title_tsv, indexed_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
        to_tsvector('search_german', $3) || to_tsvector('search_english', $3)
            || to_tsvector('search_simple', $3), $9)
    ON CONFLICT (kind, ref_id) DO UPDATE SET
        title = EXCLUDED.title, path = EXCLUDED.path, author_id = EXCLUDED.author_id,
        modified_at = EXCLUDED.modified_at, locators = EXCLUDED.locators, lang = EXCLUDED.lang,
        title_tsv = EXCLUDED.title_tsv, indexed_at = EXCLUDED.indexed_at
    RETURNING id";

const INSERT_CHUNKS: &str = "INSERT INTO search_chunk (doc_id, kind, seq, lang, body, tsv, locators, hash)
    SELECT $1, $2, u.seq, u.lang, u.body,
        CASE u.lang WHEN 'german' THEN to_tsvector('search_german', u.body)
                    WHEN 'english' THEN to_tsvector('search_english', u.body)
                    ELSE to_tsvector('search_german', u.body) || to_tsvector('search_english', u.body) END,
        $3, u.hash
    FROM unnest($4::int[], $5::text[], $6::text[], $7::text[]) AS u(seq, lang, body, hash)
    ON CONFLICT (doc_id, seq) DO NOTHING";

impl Search {
    pub(super) async fn store_doc(&self, doc: &NewDoc) -> Result<i64> {
        let mut tx = self.db.begin().await?;
        let id = store_doc_in(&mut tx, doc).await?;
        tx.commit().await?;
        Ok(id)
    }

    pub(super) async fn drop_doc(&self, kind: Kind, ref_id: i64) -> Result<()> {
        sqlx::query("DELETE FROM search_doc WHERE kind = $1 AND ref_id = $2")
            .bind(kind.code())
            .bind(ref_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub(super) async fn store_chunks(
        &self,
        doc_id: i64,
        kind: Kind,
        locators: &[i64],
        bodies: &[String],
    ) -> Result<()> {
        let mut tx = self.db.begin().await?;
        replace_chunks(&mut tx, doc_id, kind, locators, bodies).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn set_content_key(&self, doc_id: i64, key: Option<&str>) -> Result<()> {
        sqlx::query("UPDATE search_doc SET content_key = $2 WHERE id = $1")
            .bind(doc_id)
            .bind(key)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

pub(crate) struct PluginDoc<'a> {
    pub number: i64,
    pub title: &'a str,
    pub path: &'a str,
    pub body: &'a str,
    pub modified_at: i64,
}

pub(crate) async fn store_plugin_doc(tx: &mut PgConnection, doc: PluginDoc<'_>) -> Result<()> {
    let locators = vec![super::locator::locate(super::locator::Place::Org, 0)];
    let stored = NewDoc {
        kind: Kind::Plugin,
        ref_id: doc.number,
        title: doc.title.to_owned(),
        path: doc.path.to_owned(),
        author_id: None,
        modified_at: doc.modified_at,
        locators: locators.clone(),
    };
    let id = store_doc_in(tx, &stored).await?;
    let mut bodies = super::text::chunks(doc.body);
    if bodies.is_empty() {
        bodies.push(doc.title.to_owned());
    }
    replace_chunks(tx, id, Kind::Plugin, &locators, &bodies).await
}

async fn store_doc_in(tx: &mut PgConnection, doc: &NewDoc) -> Result<i64> {
    let lang = detect(&doc.title);
    let id: i64 = sqlx::query_scalar(UPSERT_DOC)
        .bind(doc.kind.code())
        .bind(doc.ref_id)
        .bind(&doc.title)
        .bind(&doc.path)
        .bind(doc.author_id)
        .bind(doc.modified_at)
        .bind(&doc.locators)
        .bind(lang.name())
        .bind(unix_now())
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("UPDATE search_chunk SET locators = $2 WHERE doc_id = $1 AND locators <> $2")
        .bind(id)
        .bind(&doc.locators)
        .execute(&mut *tx)
        .await?;
    sync_vector_locators(tx, id, &doc.locators).await?;
    Ok(id)
}

async fn sync_vector_locators(tx: &mut PgConnection, doc_id: i64, locators: &[i64]) -> Result<()> {
    if !vectors_present(tx).await? {
        return Ok(());
    }
    sqlx::query(
        "UPDATE search_chunk_vec v SET locators = $2 FROM search_chunk c
         WHERE v.chunk_id = c.id AND c.doc_id = $1 AND v.locators <> $2",
    )
    .bind(doc_id)
    .bind(locators)
    .execute(tx)
    .await?;
    Ok(())
}

pub(super) async fn vectors_present(connection: &mut PgConnection) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT to_regclass('search_chunk_vec') IS NOT NULL")
            .fetch_one(connection)
            .await?,
    )
}

async fn replace_chunks(
    tx: &mut PgConnection,
    doc_id: i64,
    kind: Kind,
    locators: &[i64],
    bodies: &[String],
) -> Result<()> {
    let seqs: Vec<i32> = (0..bodies.len())
        .map(|n| i32::try_from(n).unwrap_or(i32::MAX))
        .collect();
    let langs: Vec<&str> = bodies.iter().map(|body| detect(body).name()).collect();
    let hashes: Vec<String> = bodies.iter().map(|body| digest(body)).collect();
    sqlx::query(
        "DELETE FROM search_chunk WHERE doc_id = $1
         AND (seq, hash) NOT IN (SELECT * FROM unnest($2::int[], $3::text[]))",
    )
    .bind(doc_id)
    .bind(&seqs)
    .bind(&hashes)
    .execute(&mut *tx)
    .await?;
    sqlx::query(INSERT_CHUNKS)
        .bind(doc_id)
        .bind(kind.code())
        .bind(locators)
        .bind(&seqs)
        .bind(&langs)
        .bind(bodies)
        .bind(&hashes)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
