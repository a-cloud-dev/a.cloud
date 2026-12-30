#![expect(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use acloud_files::previews::Previews;
use acloud_platform::testing::outside::without_painter;
use acloud_platform::{FileGrant, Giving, Host, Outside, PreviewPainter};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

use crate::drive::{background, by, file, root};
use crate::harness::{Env, OTHER, TestVault};
use crate::reading_feed::allow;

const SOON: Duration = Duration::from_secs(20);
const SETTLED: Duration = Duration::from_millis(500);

struct Gate {
    places: usize,
    open: Semaphore,
    begun: AtomicUsize,
    drawn: Mutex<HashMap<String, Vec<u8>>>,
}

impl Gate {
    fn of(places: usize) -> Arc<Self> {
        Arc::new(Self {
            places,
            open: Semaphore::new(0),
            begun: AtomicUsize::new(0),
            drawn: Mutex::default(),
        })
    }

    fn begun(&self) -> usize {
        self.begun.load(Ordering::SeqCst)
    }

    async fn has_begun(&self, drawings: usize) {
        let reached = async {
            while self.begun() < drawings {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(SOON, reached).await.expect("begun");
    }
}

impl PreviewPainter for Gate {
    fn places(&self) -> usize {
        self.places
    }

    fn kept<'a>(
        &'a self,
        content: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async move { self.drawn.lock().unwrap().get(content).cloned() })
    }

    fn small<'a>(
        &'a self,
        picture: &'a Path,
        content: &'a str,
        _: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async move {
            let bytes = std::fs::read(picture).ok()?;
            self.begun.fetch_add(1, Ordering::SeqCst);
            if bytes.starts_with(b"slow") {
                let _open = self.open.acquire().await.ok()?;
            }
            if bytes.starts_with(b"broken") {
                return None;
            }
            let mut drawn = self.drawn.lock().unwrap();
            drawn.insert(content.to_owned(), bytes.clone());
            Some(bytes)
        })
    }

    fn paint<'a>(
        &'a self,
        _: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>> {
        Box::pin(async { None })
    }
}

struct Room {
    env: Env,
    gate: Arc<Gate>,
    host: Host,
}

impl Room {
    async fn of(places: usize) -> Self {
        let env = Env::new().await;
        allow(&env, env.ada, false).await;
        allow(&env, env.bob, false).await;
        let gate = Gate::of(places);
        let outside = Outside {
            painter: gate.clone(),
            ..without_painter(Arc::new(TestVault))
        };
        let host = Host::new(&env.cloud, outside);
        Self { env, gate, host }
    }

    async fn photo(&self, person: i64, text: &str) -> String {
        let home = root(&self.env, person).await;
        let name = format!("{}.png", text.replace(' ', "-"));
        let node = file(&self.env, person, home, &name, text).await;
        node.to_string()
    }

    fn acting(&self, person: i64) -> Invocation {
        Invocation {
            principal: Principal::User(person),
            ..background(&self.env)
        }
    }

    fn asks(&self, person: i64, photo: &str) -> JoinHandle<Result<Vec<u8>, CapabilityError>> {
        let (drive, by) = (self.host.drive.clone(), self.acting(person));
        let photo = photo.to_owned();
        tokio::spawn(async move { drive.picture(&by, None, &photo).await })
    }

    async fn answer(
        &self,
        asked: JoinHandle<Result<Vec<u8>, CapabilityError>>,
    ) -> Result<Vec<u8>, CapabilityError> {
        let answered = tokio::time::timeout(SOON, asked).await;
        answered.expect("answered while others draw").unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_drawn_before_waits_for_no_drawing() {
    let room = Room::of(2).await;
    let ada = room.env.ada;
    let done = room.photo(ada, "done before").await;
    let slow = room.photo(ada, "slow one").await;
    room.answer(room.asks(ada, &done)).await.unwrap();
    let held = room.asks(ada, &slow);
    room.gate.has_begun(2).await;

    let again = room.answer(room.asks(ada, &done)).await.unwrap();

    assert_eq!(again, b"done before");
    room.gate.open.add_permits(1);
    held.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn each_person_has_a_turn_and_an_app_leaves_half_the_places() {
    let room = Room::of(4).await;
    let (ada, bob) = (room.env.ada, room.env.bob);
    let mut held = Vec::new();
    for number in 0..3 {
        let photo = room.photo(ada, &format!("slow of ada {number}")).await;
        held.push(room.asks(ada, &photo));
    }
    room.gate.has_begun(1).await;
    let of_bob = room.photo(bob, "slow of bob").await;
    held.push(room.asks(bob, &of_bob));
    room.gate.has_begun(2).await;
    let third = room.photo(bob, "slow of bob again").await;
    held.push(room.asks(bob, &third));
    let theirs = room.photo(ada, "theirs").await;
    let giving = Giving {
        plugin: OTHER,
        ..by(ada)
    };
    let wanted = FileGrant {
        node: theirs.parse().unwrap(),
        can_write: false,
    };
    let gifts = &room.env.capabilities.gifts;
    gifts.give_chosen(giving, wanted).await.unwrap();
    tokio::time::sleep(SETTLED).await;

    assert_eq!(room.gate.begun(), 2);
    let other = Invocation {
        plugin: OTHER.into(),
        ..room.acting(ada)
    };
    let drawn = room.host.drive.picture(&other, None, &theirs);
    tokio::time::timeout(SOON, drawn).await.unwrap().unwrap();
    room.gate.open.add_permits(100);
    for asked in held {
        asked.await.unwrap().unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_drawing_that_fails_is_not_tried_at_each_call() {
    let room = Room::of(2).await;
    let ada = room.env.ada;
    let broken = room.photo(ada, "broken one").await;

    let first = room.answer(room.asks(ada, &broken)).await;
    let second = room.answer(room.asks(ada, &broken)).await;

    assert!(matches!(first, Err(CapabilityError::Invalid(_))));
    assert!(matches!(second, Err(CapabilityError::Invalid(_))));
    assert_eq!(room.gate.begun(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_taken_back_while_the_picture_is_drawn_keeps_it_back() {
    let room = Room::of(2).await;
    let ada = room.env.ada;
    let slow = room.photo(ada, "slow one").await;
    let asked = room.asks(ada, &slow);
    room.gate.has_begun(1).await;

    sqlx::query("DELETE FROM plugin_kind_grants WHERE person_id = $1")
        .bind(ada)
        .execute(&room.env.cloud.db)
        .await
        .unwrap();
    room.gate.open.add_permits(1);
    let answered = room.answer(asked).await;

    assert!(
        matches!(answered, Err(CapabilityError::NotFound)),
        "{answered:?}"
    );
}
