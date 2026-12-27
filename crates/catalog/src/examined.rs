use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use acloud_runtime::Description;

const MOST_KEPT: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signed {
    pub digest: String,
    pub authority: String,
}

type Kept = VecDeque<(Signed, Arc<Description>)>;

#[derive(Debug, Default)]
pub struct Examined(Mutex<Kept>);

impl Examined {
    pub(crate) async fn once<E>(
        &self,
        package: Signed,
        examine: impl Future<Output = Result<Description, E>>,
    ) -> Result<Arc<Description>, E> {
        if let Some(known) = self.known(&package) {
            return Ok(known);
        }
        let found = Arc::new(examine.await?);
        self.keep(package, Arc::clone(&found));
        Ok(found)
    }

    fn known(&self, package: &Signed) -> Option<Arc<Description>> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (_, found) = kept.iter().find(|(known, _)| known == package)?;
        Some(Arc::clone(found))
    }

    fn keep(&self, package: Signed, found: Arc<Description>) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(known, _)| *known != package);
        kept.push_back((package, found));
        if kept.len() > MOST_KEPT {
            kept.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[derive(Default)]
    struct Asked {
        examined: Examined,
        times: AtomicUsize,
    }

    impl Asked {
        async fn for_package(&self, digest: &str, authority: &str) -> usize {
            let package = Signed {
                digest: digest.to_owned(),
                authority: authority.to_owned(),
            };
            let examine = async {
                self.times.fetch_add(1, Ordering::Relaxed);
                Ok::<_, String>(Description::default())
            };
            assert!(self.examined.once(package, examine).await.is_ok());
            self.times.load(Ordering::Relaxed)
        }
    }

    #[tokio::test]
    async fn the_offer_and_the_install_of_a_package_examine_it_once() {
        let asked = Asked::default();

        assert_eq!(asked.for_package("a", "key").await, 1);
        assert_eq!(asked.for_package("a", "key").await, 1);
    }

    #[tokio::test]
    async fn the_same_package_signed_with_another_key_is_examined_again() {
        let asked = Asked::default();

        assert_eq!(asked.for_package("a", "key").await, 1);
        assert_eq!(asked.for_package("a", "another").await, 2);
    }

    #[tokio::test]
    async fn a_changed_package_is_examined_again() {
        let asked = Asked::default();

        assert_eq!(asked.for_package("a", "key").await, 1);
        assert_eq!(asked.for_package("b", "key").await, 2);
    }

    #[tokio::test]
    async fn an_examination_that_failed_is_not_kept() {
        let asked = Asked::default();
        let package = Signed {
            digest: "a".to_owned(),
            authority: "key".to_owned(),
        };
        let busy = async { Err("busy") };
        assert_eq!(asked.examined.once(package, busy).await, Err("busy"));

        assert_eq!(asked.for_package("a", "key").await, 1);
    }

    #[tokio::test]
    async fn only_the_newest_examinations_are_kept() {
        let asked = Asked::default();
        for number in 0..=MOST_KEPT {
            asked.for_package(&number.to_string(), "key").await;
        }

        let newest = MOST_KEPT.to_string();
        assert_eq!(asked.for_package(&newest, "key").await, MOST_KEPT + 1);
        assert_eq!(asked.for_package("0", "key").await, MOST_KEPT + 2);
    }
}
