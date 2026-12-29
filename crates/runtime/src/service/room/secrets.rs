use std::sync::{Arc, Weak};

use tokio_util::task::AbortOnDropHandle;

use super::{Order, Room};
use crate::service::{
    Failure, KeptKey, SignInForm,
    event::{Event, Outcome},
};

const ENDED: &str = "the connection has ended";
const FAILED: &str = "the key cannot be read right now";

pub(in crate::service) struct Asked {
    room: Weak<Room>,
    step: u64,
    name: String,
    form: SignInForm,
    is_answered: bool,
}

fn word(failure: Failure) -> String {
    match failure {
        Failure::Denied => "denied".to_owned(),
        Failure::Invalid => "invalid".to_owned(),
        Failure::Missing => "missing".to_owned(),
        Failure::Limit => "limit".to_owned(),
        Failure::Unavailable(reason) => reason,
    }
}

impl Asked {
    pub(in crate::service) fn name(&self) -> &str {
        &self.name
    }

    pub(in crate::service) const fn form(&self) -> &SignInForm {
        &self.form
    }

    pub(in crate::service) fn answer(mut self, sent: Result<(), Failure>) {
        self.tell(sent);
    }

    fn tell(&mut self, sent: Result<(), Failure>) {
        if std::mem::replace(&mut self.is_answered, true) {
            return;
        }
        if let Some(room) = self.room.upgrade() {
            room.push(Event::Answered(Outcome {
                step: self.step,
                answer: sent.map(|()| Vec::new()).map_err(word),
            }));
        }
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.tell(Err(Failure::Unavailable(ENDED.to_owned())));
    }
}

impl Room {
    pub(crate) fn send_secret(
        self: &Arc<Self>,
        line: u64,
        name: Option<String>,
        form: Option<SignInForm>,
    ) -> u64 {
        let (step, is_full, orders) = {
            let mut state = self.state();
            state.last += 1;
            state.steps += 1;
            let is_full = state.steps > self.limits.max_steps_waiting;
            let orders = state.lines.get(&line).map(|found| found.orders.clone());
            (state.last, is_full, orders)
        };
        let form = form.filter(SignInForm::is_sensible);
        let Some((name, form)) = name.zip(form) else {
            self.push(Event::Answered(Outcome {
                step,
                answer: Err(word(Failure::Invalid)),
            }));
            return step;
        };
        let asked = Asked {
            room: Arc::downgrade(self),
            step,
            name,
            form,
            is_answered: false,
        };
        if is_full {
            asked.answer(Err(Failure::Limit));
        } else if let Some(orders) = orders {
            drop(orders.try_send(Order::Secret(asked)));
        }
        step
    }

    pub(in crate::service) async fn kept_key(
        &self,
        line: u64,
        name: &str,
    ) -> Result<KeptKey, Failure> {
        let target = self
            .state()
            .lines
            .get(&line)
            .and_then(|found| found.target.clone());
        let target = target.ok_or(Failure::Invalid)?;
        let (host, name) = (self.host.clone(), name.to_owned());
        let asking = tokio::spawn(async move { host.kept_key(&target, &name).await });
        let failed = || Err(Failure::Unavailable(FAILED.to_owned()));
        match tokio::time::timeout(self.limits.lookup, AbortOnDropHandle::new(asking)).await {
            Ok(answer) => answer.unwrap_or_else(|_| failed()),
            Err(_) => failed(),
        }
    }
}
