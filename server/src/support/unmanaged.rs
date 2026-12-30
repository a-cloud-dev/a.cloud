use acloud_api::{LeftThingDelay, LeftThingState, LeftThingView, UnmanagedResourceView};
use acloud_base::secret::unix_now;
use acloud_catalog::name_of;
use acloud_core::Cloud;
use acloud_rights::resources::{Decision, Kept, Unmanaged};

use crate::support::by::Operator;

const AUDIT_LANGUAGE: &str = "en";
const TIME_TO_ANSWER: i64 = 24 * 60 * 60;

fn left(kept: Kept, is_on: bool, now: i64) -> LeftThingView {
    let is_late = kept.decided_at.is_some_and(|at| now - at > TIME_TO_ANSWER);
    LeftThingView {
        name: kept.name,
        size: kept.size,
        at: kept.left_at,
        state: match kept.decided {
            None => LeftThingState::Undecided,
            Some(Decision::Given) => LeftThingState::HandingOver,
            Some(Decision::Delete) => LeftThingState::Deleting,
        },
        delay: match kept.decided {
            Some(_) if !is_on => Some(LeftThingDelay::AppIsOff),
            Some(_) if is_late => Some(LeftThingDelay::NoAnswer),
            _ => None,
        },
        may_be_done: kept.may_be_done,
    }
}

fn shown((app, one, more_of_app): (String, Unmanaged, i64), now: i64) -> UnmanagedResourceView {
    let is_number = one.id.bytes().all(|byte| byte.is_ascii_digit());
    UnmanagedResourceView {
        id: one.number,
        app,
        kind: one.kind,
        number: (is_number && one.left.is_none()).then_some(one.id),
        created_at: one.created_at,
        shared_with: one.shared_with,
        left: one.left.map(|kept| left(kept, one.is_on, now)),
        more_of_app,
    }
}

pub async fn label(cloud: &Cloud, number: i64) -> laravel::Result<Option<String>> {
    let Some((plugin, name)) = cloud.app_rights.said_of(number).await? else {
        return Ok(None);
    };
    let app = name_of(&mut *cloud.connection().await?, &plugin, AUDIT_LANGUAGE).await?;
    Ok(Some(format!("{app}: {name}")))
}

pub async fn list(
    cloud: &Cloud,
    operator: &Operator,
    language: &str,
) -> laravel::Result<Vec<UnmanagedResourceView>> {
    let found = cloud.app_rights.unmanaged(&operator.by(cloud)).await?;
    let mut connection = cloud.connection().await?;
    let mut views = Vec::with_capacity(found.len());
    for of_app in found.chunk_by(|one, next| one.plugin == next.plugin) {
        let app = name_of(&mut connection, &of_app[0].plugin, language).await?;
        let shown_of_app = i64::try_from(of_app.len()).unwrap_or(i64::MAX);
        for (place, one) in of_app.iter().enumerate() {
            let is_last = place + 1 == of_app.len();
            let more = if is_last {
                one.of_app - shown_of_app
            } else {
                0
            };
            views.push(shown((app.clone(), one.clone(), more), unix_now()));
        }
    }
    Ok(views)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = TIME_TO_ANSWER;

    fn delay(decided: Option<Decision>, is_on: bool, now: i64) -> Option<LeftThingDelay> {
        let kept = Kept {
            name: None,
            size: None,
            left_at: 0,
            decided,
            decided_at: decided.map(|_| 0),
            may_be_done: false,
        };
        left(kept, is_on, now).delay
    }

    #[test]
    fn a_row_says_why_an_answer_is_missing_only_after_a_decision() {
        let decided = Some(Decision::Delete);

        assert_eq!(delay(None, false, 9 * DAY), None);
        assert_eq!(delay(decided, true, DAY), None);
        assert_eq!(
            delay(decided, true, DAY + 1),
            Some(LeftThingDelay::NoAnswer)
        );
        assert_eq!(
            delay(decided, false, 9 * DAY),
            Some(LeftThingDelay::AppIsOff)
        );
    }
}
