use acloud_base::audit::{self, Event, Outcome, text_details};
use acloud_base::relayed;
use acloud_base::secret::{digest, unix_now};
use acloud_base::{Attempts, Db, Error, Result, address_key};
use sqlx::{PgConnection, PgPool};

use crate::identity::lift_code_pause;
use crate::person_named;

const ONE_HOUR: i64 = 3600;
const ONE_DAY: i64 = 86_400;
const HOUR_OF_STRANGERS: Attempts = Attempts::new(30, ONE_HOUR);
const DAY_OF_STRANGERS: Attempts = Attempts::new(100, ONE_DAY);
const HOUR_OF_ONE_PLACE: Attempts = Attempts::new(30, ONE_HOUR);
const DAY_OF_ALL_NETWORKS: Attempts = Attempts::new(100, ONE_DAY);
const DAY_OF_APP_NETWORKS: Attempts = Attempts::new(100, ONE_DAY);
const NETWORK: &str = "network";
const BROWSER: &str = "browser";
const APP_NETWORK: &str = "app-network";
const NOTES_OF_AN_HOUR: Attempts = Attempts::new(1, ONE_HOUR);
const KNOWN_FOR: i64 = 90 * ONE_DAY;
const SEEN_AGAIN_AFTER: i64 = ONE_HOUR;
const PLACES_OF_A_KIND: i64 = 32;
const REMEMBER: &str = "WITH oldest AS (
       DELETE FROM account_places WHERE user_id = $1 AND place IN (
         SELECT place FROM (
           SELECT place, row_number() OVER (PARTITION BY kind ORDER BY seen_at DESC, place) AS number
           FROM account_places
           WHERE user_id = $1 AND NOT forgotten AND NOT place = ANY($2)) AS kept
         WHERE number >= $6)
     )
     INSERT INTO account_places AS known (user_id, place, kind, seen_at)
     SELECT $1, new.place, new.kind, $4 FROM unnest($2::bytea[], $3::text[]) AS new (place, kind)
     ON CONFLICT (user_id, place) DO UPDATE SET
       seen_at = $4,
       kind = CASE WHEN known.kind = 'app-network' THEN EXCLUDED.kind ELSE known.kind END
     WHERE known.seen_at <= $5 OR (known.kind = 'app-network' AND EXCLUDED.kind <> 'app-network')";
const PERSON: &str = concat!(
    "SELECT found.id, COALESCE(found.id::text, 'x:' || lower($1)) FROM (SELECT ",
    person_named!("$1"),
    " AS id) AS found"
);
const RETRIES_THAT_COUNT: Attempts = Attempts::new(1, ONE_DAY);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    kind: &'static str,
    key: [u8; 32],
}

impl Place {
    #[must_use]
    pub fn network(address: &str) -> Option<Self> {
        if relayed::relay().is_some() {
            return None;
        }
        address.parse::<std::net::IpAddr>().ok()?;
        Some(Self::of(NETWORK, &address_key(address)))
    }

    #[must_use]
    pub fn app_network(address: &str) -> Option<Self> {
        Self::network(address).map(|place| Self {
            kind: APP_NETWORK,
            ..place
        })
    }

    #[must_use]
    pub fn browser(secret: &str) -> Self {
        Self::of(BROWSER, secret)
    }

    fn of(kind: &'static str, value: &str) -> Self {
        Self {
            kind,
            key: digest(&format!("{kind}|{value}")),
        }
    }
}

#[derive(Debug)]
pub struct Admission {
    budgets: Vec<(Attempts, String)>,
    subject: String,
}

#[derive(Clone)]
pub struct Guesses {
    db: PgPool,
    base: Db,
}

impl Guesses {
    #[must_use]
    pub fn new(db: PgPool) -> Self {
        Self {
            base: Db::new(db.clone()),
            db,
        }
    }

    pub async fn admit(&self, login: &str, places: &[Place]) -> Result<Admission> {
        let (person, subject) = self.person(login).await?;
        let known = self.known(person, places).await?;
        let budgets = budgets(&subject, known);
        for (budget, key) in &budgets {
            budget.count(&self.base, key).await?;
        }
        Ok(Admission { budgets, subject })
    }

    pub async fn forgive(&self, admission: &Admission) -> Result<()> {
        for (_, key) in &admission.budgets {
            Attempts::take_back(&self.base, key).await?;
        }
        Ok(())
    }

    pub async fn count_once(&self, admission: &Admission, secret: &str) -> Result<()> {
        let seen = hex(&digest(secret));
        let key = format!("guess-again|{}|{seen}", admission.subject);
        match RETRIES_THAT_COUNT.count(&self.base, &key).await {
            Ok(()) => Ok(()),
            Err(Error::Throttled) => self.forgive(admission).await,
            Err(error) => Err(error),
        }
    }

    pub async fn subject(&self, login: &str) -> Result<String> {
        Ok(self.person(login).await?.1)
    }

    pub async fn note(&self, login: &str, address: &str, method: &str, reason: &str) -> Result<()> {
        let (person, subject) = self.person(login).await?;
        let once = format!("guess-noted|{subject}|{reason}");
        match NOTES_OF_AN_HOUR.count(&self.base, &once).await {
            Ok(()) => {}
            Err(Error::Throttled) => return Ok(()),
            Err(error) => return Err(error),
        }
        let name: Option<String> = sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
            .bind(person)
            .fetch_optional(&self.db)
            .await?;
        let (Some(person), Some(name)) = (person, name) else {
            return Ok(());
        };
        let details = serde_json::json!({ "method": method, "reason": reason });
        let event = Event::new(Some(person), "auth.login", Outcome::Fail)
            .about("user", &person.to_string(), &name)
            .sent_from(address, "")
            .with(text_details(details));
        audit::note(
            &self.base,
            Event {
                actor_name: name,
                ..event
            },
        )
        .await
    }

    async fn person(&self, login: &str) -> Result<(Option<i64>, String)> {
        Ok(sqlx::query_as(PERSON)
            .bind(login)
            .fetch_one(&self.db)
            .await?)
    }

    async fn known(&self, person: Option<i64>, places: &[Place]) -> Result<Option<Place>> {
        let keys: Vec<&[u8]> = places.iter().map(|place| place.key.as_slice()).collect();
        let found: Option<(Vec<u8>, String)> = sqlx::query_as(
            "SELECT place, kind FROM account_places
             WHERE user_id = $1 AND place = ANY($2) AND seen_at > $3 AND NOT forgotten
             ORDER BY array_position(ARRAY['browser', 'network', 'app-network'], kind) LIMIT 1",
        )
        .bind(person)
        .bind(keys)
        .bind(unix_now() - KNOWN_FOR)
        .fetch_optional(&self.db)
        .await?;
        Ok(found.and_then(|(key, kind)| {
            let kind = [BROWSER, NETWORK, APP_NETWORK]
                .into_iter()
                .find(|known| *known == kind)?;
            let place = places.iter().find(|place| place.key.as_slice() == key)?;
            Some(Place { kind, ..*place })
        }))
    }

    pub async fn has_signed_in_from(&self, person: i64, places: &[Place]) -> Result<bool> {
        let known = self.known(Some(person), places).await?;
        Ok(known.is_some_and(|place| place.kind != APP_NETWORK))
    }

    pub async fn has_forgotten(&self, person: i64, place: &Place) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM account_places
             WHERE user_id = $1 AND place = $2 AND forgotten)",
        )
        .bind(person)
        .bind(place.key.as_slice())
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn know(&self, person: i64, places: &[Place]) -> Result<()> {
        let mut connection = self.db.acquire().await?;
        remember(&mut connection, person, places).await
    }

    pub async fn know_by_app_password(
        &self,
        person: i64,
        token_id: i64,
        places: &[Place],
    ) -> Result<()> {
        let mut held = self.db.begin().await?;
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR KEY SHARE")
            .bind(person)
            .execute(&mut *held)
            .await?;
        let lives: Option<i64> =
            sqlx::query_scalar("SELECT id FROM app_tokens WHERE id = $1 FOR KEY SHARE")
                .bind(token_id)
                .fetch_optional(&mut *held)
                .await?;
        if lives.is_some() {
            remember(&mut held, person, places).await?;
        }
        held.commit().await?;
        Ok(())
    }

    pub async fn prune_places(&self) -> Result<u64> {
        let removed = sqlx::query("DELETE FROM account_places WHERE seen_at <= $1")
            .bind(unix_now() - KNOWN_FOR)
            .execute(&self.db)
            .await?;
        Ok(removed.rows_affected())
    }
}

fn budgets(subject: &str, known: Option<Place>) -> Vec<(Attempts, String)> {
    let Some(place) = known else {
        return vec![
            (HOUR_OF_STRANGERS, hour_key(subject)),
            (DAY_OF_STRANGERS, day_key(subject)),
        ];
    };
    let own = format!("guess-place|{subject}|{}", hex(&place.key));
    let mut budgets = vec![(HOUR_OF_ONE_PLACE, own)];
    if place.kind == NETWORK {
        budgets.push((DAY_OF_ALL_NETWORKS, networks_key(subject)));
    }
    if place.kind == APP_NETWORK {
        budgets.push((DAY_OF_APP_NETWORKS, app_networks_key(subject)));
    }
    budgets
}

pub async fn remember(c: &mut PgConnection, person: i64, places: &[Place]) -> Result<()> {
    if places.is_empty() {
        return Ok(());
    }
    let keys: Vec<&[u8]> = places.iter().map(|place| place.key.as_slice()).collect();
    let kinds: Vec<&str> = places.iter().map(|place| place.kind).collect();
    let now = unix_now();
    sqlx::query(REMEMBER)
        .bind(person)
        .bind(keys)
        .bind(kinds)
        .bind(now)
        .bind(now - SEEN_AGAIN_AFTER)
        .bind(PLACES_OF_A_KIND)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn forget_places(c: &mut PgConnection, people: &[i64]) -> Result<()> {
    sqlx::query("DELETE FROM account_places WHERE user_id = ANY($1) AND kind <> $2")
        .bind(people)
        .bind(BROWSER)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE account_places SET forgotten = true, seen_at = $2 WHERE user_id = ANY($1)")
        .bind(people)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

pub async fn lift(base: &Db, person: i64) -> Result<()> {
    let subject = person.to_string();
    Attempts::forget(base, &hour_key(&subject)).await?;
    Attempts::forget(base, &day_key(&subject)).await?;
    Attempts::forget(base, &networks_key(&subject)).await?;
    Attempts::forget(base, &app_networks_key(&subject)).await?;
    lift_code_pause(base, person).await
}

fn hour_key(subject: &str) -> String {
    format!("guess-hour|{subject}")
}

fn day_key(subject: &str) -> String {
    format!("guess-day|{subject}")
}

fn networks_key(subject: &str) -> String {
    format!("guess-networks|{subject}")
}

fn app_networks_key(subject: &str) -> String {
    format!("guess-app-networks|{subject}")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
