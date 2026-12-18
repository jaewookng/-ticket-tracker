//! The plan a ticket follows from the moment it opens.
//!
//! Each ticket type starts with a fixed list of stages, and you can add steps
//! of your own as the work grows, such as one call per caregiver. The first
//! step that isn't done or skipped is the current one; the ones after it wait
//! until you get there. Some stages tick themselves off when the log shows they
//! happened, such as "Find a caregiver to cover" when someone says yes.

use crate::models::{EventKind, NewEvent, Outcome, TicketType};

/// One stage of a plan: a short key the app matches on, and the words shown.
pub type Stage = (&'static str, &'static str);

pub const COVER: &str = "cover";
pub const CLOSE: &str = "close";

/// Keys of steps you add yourself start with this, followed by a number.
pub const CUSTOM: &str = "x";

/// Whether a step is one you added rather than part of the template.
pub fn is_custom(key: &str) -> bool {
    key.strip_prefix(CUSTOM)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The stages a new ticket of this type starts with, in order.
pub fn template(kind: TicketType) -> &'static [Stage] {
    match kind {
        TicketType::CallOff => &[
            (COVER, "Find a caregiver to cover"),
            ("tell_client", "Alert the family"),
            ("tell_caregiver", "Confirm the time with the caregiver"),
            ("wellsky", "Update the shift in WellSky"),
            (CLOSE, "Close the ticket"),
        ],
        TicketType::ScheduleChange => &[
            ("new_time", "Confirm the hours with the family"),
            (COVER, "Find caregivers for every shift"),
            ("tell_client", "Alert the family"),
            ("wellsky", "Update the shifts in WellSky"),
            (CLOSE, "Close the ticket"),
        ],
        TicketType::ClientPause => &[
            ("confirm", "Confirm with the family"),
            ("tell_caregiver", "Tell the caregiver"),
            ("wellsky", "Update the shifts in WellSky"),
            (CLOSE, "Close the ticket"),
        ],
        TicketType::NewClient => &[
            ("care_plan", "Get the care plan and hours"),
            (COVER, "Find caregivers who fit"),
            ("meet", "Set up the meet and greet"),
            ("wellsky", "Add the schedule in WellSky"),
            ("first_shift", "Confirm the first shift with both"),
            (CLOSE, "Close the ticket"),
        ],
        TicketType::CaregiverIssue => &[
            ("hear", "Hear the caregiver out"),
            ("check_client", "Check in with the client"),
            ("decide", "Decide what happens next"),
            ("write_up", "Write up a note"),
            (CLOSE, "Close the ticket"),
        ],
        TicketType::ClientIssue => &[
            ("hear", "Hear the client out"),
            ("check_caregiver", "Talk with the caregiver"),
            ("fix", "Fix it or escalate"),
            ("follow_up", "Follow up with the client"),
            (CLOSE, "Close the ticket"),
        ],
        TicketType::Other => &[("work", "Work the ticket"), (CLOSE, "Close the ticket")],
    }
}

/// The plan for a shift left open because its caregiver moved to another
/// case: find someone, then tell the family.
pub fn cascade_template() -> &'static [Stage] {
    &[
        (COVER, "Find coverage"),
        ("tell_client", "Alert the family"),
        ("wellsky", "Update the shift in WellSky"),
        (CLOSE, "Close the ticket"),
    ]
}

/// Which stages a log entry finishes, with a short note on why.
///
/// Only a call-off is covered by one yes; a case with many shifts keeps going
/// until you say every shift is covered. A key that isn't in the ticket's plan
/// simply matches nothing.
pub fn finished_by(kind: TicketType, event: &NewEvent) -> Vec<(&'static str, String)> {
    let who = contact(event);
    if event.outcome == Some(Outcome::ReachedYes) && kind == TicketType::CallOff {
        let note = match who {
            Some(name) => format!("{name} said yes"),
            None => "Someone said yes".to_string(),
        };
        return vec![(COVER, note)];
    }
    if event.kind == EventKind::ShiftChange {
        let mut out = vec![("new_time", "Shift changed".to_string())];
        if kind == TicketType::CallOff {
            let note = match who {
                Some(name) => format!("{name} is covering"),
                None => "Shift changed".to_string(),
            };
            out.push((COVER, note));
        }
        return out;
    }
    Vec::new()
}

fn contact(event: &NewEvent) -> Option<&str> {
    event
        .contact_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
}

/// What a call does to a step you added that names the person called, such
/// as "Call Maria Ortiz": a yes or a no finishes it, anything else leaves a
/// note and keeps it open. Returns whether it's finished, and the note.
pub fn call_result(event: &NewEvent) -> Option<(bool, String)> {
    contact(event)?;
    let said = event
        .note
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    let with = |base: &str| match said {
        Some(n) => format!("{base}: {n}"),
        None => base.to_string(),
    };
    let result = match event.outcome? {
        Outcome::ReachedYes => (true, said.map_or("Said yes".to_string(), str::to_string)),
        Outcome::ReachedNo => (true, with("Said no")),
        Outcome::Voicemail => (false, "Left a voicemail".to_string()),
        Outcome::NoAnswer => (false, "No answer".to_string()),
        Outcome::WillCallBack => (false, "Will call back".to_string()),
        Outcome::WrongNumber => (false, "Wrong number".to_string()),
    };
    Some(result)
}

/// Whether a step's words name this person, ignoring case.
pub fn names(text: &str, person: &str) -> bool {
    let person = person.trim().to_lowercase();
    !person.is_empty() && text.to_lowercase().contains(&person)
}

/// The stage that a next step of the same meaning finishes, if any.
///
/// The rules suggest steps such as "Notify the client"; ticking one of those
/// ticks the matching stage, and the other way round.
pub fn key_for_step(text: &str) -> Option<&'static str> {
    let text = text.trim().to_lowercase();
    let key = match text.as_str() {
        "update the shift in wellsky"
        | "update the shifts in wellsky"
        | "add the schedule in wellsky" => "wellsky",
        "notify the client"
        | "confirm with the client"
        | "tell the client who's coming"
        | "alert the family" => "tell_client",
        "notify the caregiver" | "confirm the time with the caregiver" | "tell the caregiver" => {
            "tell_caregiver"
        }
        "close the ticket" => CLOSE,
        _ => return None,
    };
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EventSource;

    fn event(kind: EventKind, outcome: Option<Outcome>, who: Option<&str>) -> NewEvent {
        NewEvent {
            ticket_id: 1,
            at: None,
            kind,
            contact_ref: None,
            contact_name: who.map(str::to_string),
            phone: None,
            outcome,
            note: None,
            source: EventSource::Manual,
            transcript: None,
            follow_up_at: None,
            next_step: None,
        }
    }

    #[test]
    fn every_plan_ends_by_closing_and_has_unique_keys() {
        let all = TicketType::ALL.iter().map(|k| template(*k));
        for stages in all.chain([cascade_template()]) {
            let kind = stages[0].0;
            assert_eq!(stages.last().unwrap().0, CLOSE, "{kind:?}");
            let mut keys: Vec<_> = stages.iter().map(|s| s.0).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), stages.len(), "{kind:?}");
        }
    }

    #[test]
    fn a_yes_or_a_shift_change_covers_a_call_off_only() {
        let yes = event(
            EventKind::CallOut,
            Some(Outcome::ReachedYes),
            Some("Dana Holt"),
        );
        assert_eq!(
            finished_by(TicketType::CallOff, &yes),
            vec![(COVER, "Dana Holt said yes".to_string())]
        );
        // One yes doesn't fill a case with many shifts.
        assert!(finished_by(TicketType::ScheduleChange, &yes).is_empty());
        let moved = event(EventKind::ShiftChange, None, Some("Tomas Reyes"));
        assert!(finished_by(TicketType::CallOff, &moved)
            .iter()
            .any(|(k, _)| *k == COVER));
        assert!(!finished_by(TicketType::ScheduleChange, &moved)
            .iter()
            .any(|(k, _)| *k == COVER));
        let voicemail = event(
            EventKind::CallOut,
            Some(Outcome::Voicemail),
            Some("Dana Holt"),
        );
        assert!(finished_by(TicketType::CallOff, &voicemail).is_empty());
    }

    #[test]
    fn a_call_finishes_or_notes_the_step_that_names_the_person() {
        let mut yes = event(
            EventKind::CallOut,
            Some(Outcome::ReachedYes),
            Some("Maria Ortiz"),
        );
        yes.note = Some("Takes Dec 25 day and night".into());
        assert_eq!(
            call_result(&yes),
            Some((true, "Takes Dec 25 day and night".into()))
        );
        let vm = event(
            EventKind::CallOut,
            Some(Outcome::Voicemail),
            Some("Omar Fields"),
        );
        assert_eq!(call_result(&vm), Some((false, "Left a voicemail".into())));
        let nobody = event(EventKind::CallOut, Some(Outcome::ReachedYes), None);
        assert_eq!(call_result(&nobody), None);
        assert!(names("Call Maria Ortiz", " maria ortiz"));
        assert!(!names("Call Maria Ortiz", ""));
        assert!(is_custom("x12"));
        assert!(!is_custom("x") && !is_custom("cover") && !is_custom("xa"));
    }

    #[test]
    fn rule_steps_map_to_their_stage() {
        assert_eq!(key_for_step("Notify the client"), Some("tell_client"));
        assert_eq!(
            key_for_step(" Confirm with the client "),
            Some("tell_client")
        );
        assert_eq!(key_for_step("Update the shift in WellSky"), Some("wellsky"));
        assert_eq!(key_for_step("Call Dana back"), None);
        for kind in TicketType::ALL {
            for (key, text) in template(*kind) {
                if let Some(found) = key_for_step(text) {
                    assert_eq!(found, *key, "{text}");
                }
            }
        }
    }
}
