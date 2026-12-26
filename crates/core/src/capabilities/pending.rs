use super::work::Effect;

#[derive(Clone, Default)]
pub(super) struct Pending {
    pub(super) effects: Vec<Effect>,
    pub(super) bytes: usize,
}

impl Pending {
    pub(super) fn add(&mut self, effects: Vec<Effect>, bytes: usize) {
        self.effects.extend(effects);
        self.bytes = bytes;
    }

    pub(super) fn drop_queued(&mut self, name: &str, key: &str) -> bool {
        let before = self.effects.len();
        let mut freed = 0;
        self.effects.retain(|one| {
            let is_dropped = one.queues(name, key);
            if is_dropped {
                freed += one.size();
            }
            !is_dropped
        });
        self.bytes -= freed;
        self.effects.len() < before
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn job(key: &str) -> Effect {
        Effect::new("job", "digest", Some(key.to_owned()), json!({"input": key}))
    }

    #[test]
    fn the_running_size_is_the_size_of_what_is_held() {
        let mut pending = Pending::default();
        let effects = vec![job("a"), job("bb")];
        let bytes = effects.iter().map(Effect::size).sum();

        pending.add(effects, bytes);
        let was_dropped = pending.drop_queued("digest", "a");

        assert!(was_dropped);
        assert_eq!(pending.bytes, job("bb").size());
        assert!(!pending.drop_queued("digest", "a"));
    }
}
