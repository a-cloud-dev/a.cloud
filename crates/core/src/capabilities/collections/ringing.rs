use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarDuration,
    ICalendarParameterValue, ICalendarProperty, ICalendarRelated, ICalendarValue,
};

use crate::calendar::range;

pub(super) const LATE: i64 = 3_600;
pub(super) const MAX_LEAD: i64 = 28 * 86_400;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Ring {
    pub(super) start: i64,
    pub(super) minutes: i64,
    pub(super) fires: i64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Schedule {
    pub(super) ringing: Vec<Ring>,
    pub(super) next: Option<i64>,
}

struct Trigger {
    offset: i64,
    is_from_end: bool,
}

fn seconds(length: &ICalendarDuration) -> i64 {
    let days = i64::from(length.weeks) * 7 + i64::from(length.days);
    let total = days * 86_400
        + i64::from(length.hours) * 3_600
        + i64::from(length.minutes) * 60
        + i64::from(length.seconds);
    if length.neg { -total } else { total }
}

fn trigger(alarm: &ICalendarComponent) -> Option<Trigger> {
    let found = alarm
        .entries
        .iter()
        .find(|entry| entry.name == ICalendarProperty::Trigger)?;
    let is_from_end = found.params.iter().any(|param| {
        matches!(
            param.value,
            ICalendarParameterValue::Related(ICalendarRelated::End)
        )
    });
    let ICalendarValue::Duration(length) = found.values.first()? else {
        return None;
    };
    let offset = seconds(length);
    (offset.abs() <= MAX_LEAD).then_some(Trigger {
        offset,
        is_from_end,
    })
}

fn is_master(component: &ICalendarComponent) -> bool {
    component.component_type == ICalendarComponentType::VEvent
        && !component
            .entries
            .iter()
            .any(|entry| entry.name == ICalendarProperty::RecurrenceId)
}

fn triggers(data: &str) -> Vec<Trigger> {
    let Ok(calendar) = ICalendar::parse(data) else {
        return Vec::new();
    };
    let Some(master) = calendar.components.iter().find(|one| is_master(one)) else {
        return Vec::new();
    };
    master
        .component_ids
        .iter()
        .filter_map(|id| calendar.components.get(usize::try_from(*id).ok()?))
        .filter(|child| child.component_type == ICalendarComponentType::VAlarm)
        .filter_map(trigger)
        .collect()
}

pub(super) fn schedule(data: &str, now: i64) -> Schedule {
    let triggers = triggers(data);
    let mut answer = Schedule::default();
    if triggers.is_empty() {
        return answer;
    }
    let spans = range::occurrences(data, now - MAX_LEAD - LATE, now + 2 * MAX_LEAD);
    for trigger in &triggers {
        for span in &spans {
            let anchor = if trigger.is_from_end {
                span.end
            } else {
                span.start
            };
            let fires = anchor + trigger.offset;
            if fires > now {
                answer.next = Some(answer.next.map_or(fires, |next| next.min(fires)));
            } else if fires > now - LATE {
                answer.ringing.push(Ring {
                    start: span.start,
                    minutes: -trigger.offset / 60,
                    fires,
                });
            }
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 1_773_133_200;

    fn event(rule: &str, trigger: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\n{rule}BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER{trigger}\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    #[test]
    fn an_alarm_rings_for_an_hour_and_not_longer() {
        let data = event("", ":-PT15M");
        let fires = START - 900;

        let before = schedule(&data, fires - 1);
        assert!(before.ringing.is_empty());
        assert_eq!(before.next, Some(fires));
        assert_eq!(schedule(&data, fires).ringing.len(), 1);
        assert_eq!(schedule(&data, fires + LATE - 1).ringing.len(), 1);
        assert_eq!(schedule(&data, fires + LATE), Schedule::default());
    }

    #[test]
    fn a_series_names_its_next_alarm_and_the_end_can_be_the_anchor() {
        let data = event("RRULE:FREQ=DAILY\r\n", ";RELATED=END:PT5M");
        let fires = START + 3_600 + 300;

        let found = schedule(&data, fires + 1);

        assert_eq!(found.ringing.len(), 1);
        assert_eq!(found.next, Some(fires + 86_400));
    }
}
