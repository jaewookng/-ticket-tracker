//! The rules that decide a ticket's state after each log entry.
//!
//! Rules are plain code with no AI involved, so the same entry always gives
//! the same result. The AI only helps fill in the entry.

use chrono::{DateTime, Duration, Utc};

use crate::models::{
    Candidate, CandidateStatus, EventKind, NewEvent, Outcome, Status, Ticket, TicketEvent,
};
use crate::settings::Settings;

/// Follow-up timing, taken from the settings.
#[derive(Debug, Clone, Copy)]
pub struct RuleSettings {
    pub followup_min: i64,
    pub urgent_followup_min: i64,
    pub urgent_window_hours: i64,
    pub callback_min: i64,
}

impl From<&Settings> for RuleSettings {
    fn from(s: &Settings) -> Self {
        RuleSettings {
            followup_min: s.followup_min,
            urgent_followup_min: s.urgent_followup_min,
            urgent_window_hours: s.urgent_window_hours,
            callback_min: s.callback_min,
        }
    }
}

impl Default for RuleSettings {
    fn default() -> Self {
        (&Settings::default()).into()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepPlan {
    pub text: String,
    pub due_at: Option<DateTime<Utc>>,
}

/// What the rules decided. The caller writes it to the database.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleOutcome {
    pub status: Status,
    pub waiting_on: Option<String>,
    pub follow_up_at: Option<DateTime<Utc>>,
    pub flagged: bool,
    pub candidate_updates: Vec<(i64, CandidateStatus)>,
    /// When true, earlier rule-made steps that aren't done are closed and
    /// replaced by `steps`. Steps you added yourself are never touched.
    pub replace_rule_steps: bool,
    pub steps: Vec<StepPlan>,
}

impl RuleOutcome {
    fn keep(ticket: &Ticket) -> Self {
        RuleOutcome {
            status: ticket.status,
            waiting_on: ticket.waiting_on.clone(),
            follow_up_at: ticket.follow_up_at,
            flagged: ticket.flagged,
            candidate_updates: Vec::new(),
            replace_rule_steps: false,
            steps: Vec::new(),
        }
    }

    fn step(&mut self, text: impl Into<String>, due_at: Option<DateTime<Utc>>) {
        self.steps.push(StepPlan {
            text: text.into(),
            due_at,
        });
    }
}

pub fn normalize_name(name: &str) -> String {
    name.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn same_person(
    a_ref: Option<&str>,
    a_name: Option<&str>,
    b_ref: Option<&str>,
    b_name: Option<&str>,
) -> bool {
    if let (Some(a), Some(b)) = (a_ref, b_ref) {
        if !a.is_empty() && !b.is_empty() {
            return a == b;
        }
    }
    match (a_name, b_name) {
        (Some(a), Some(b)) => {
            let (a, b) = (normalize_name(a), normalize_name(b));
            !a.is_empty() && a == b
        }
        _ => false,
    }
}

/// Decides the ticket's new state after `event` is logged.
///
/// `prior_events` are the ticket's earlier events, not including `event`.
pub fn apply(
    ticket: &Ticket,
    candidates: &[Candidate],
    prior_events: &[TicketEvent],
    event: &NewEvent,
    now: DateTime<Utc>,
    settings: &RuleSettings,
) -> RuleOutcome {
    let mut out = RuleOutcome::keep(ticket);

    // A closed ticket only collects the entry.
    if ticket.status.is_closed() {
        return out;
    }

    let name = event
        .contact_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned);
    let display = name.clone().unwrap_or_else(|| "them".to_owned());

    let candidate = candidates.iter().find(|c| {
        same_person(
            c.caregiver_ref.as_deref(),
            Some(&c.caregiver_name),
            event.contact_ref.as_deref(),
            event.contact_name.as_deref(),
        )
    });

    let urgent = ticket
        .shift_start
        .is_some_and(|start| start <= now + Duration::hours(settings.urgent_window_hours));
    let wait = Duration::minutes(if urgent {
        settings.urgent_followup_min
    } else {
        settings.followup_min
    });
    let default_follow_up = event.follow_up_at.unwrap_or(now + wait);

    // The next caregiver to try, after this event's change is applied.
    let next_candidate = |exclude: Option<i64>| -> Option<&Candidate> {
        candidates
            .iter()
            .filter(|c| c.status == CandidateStatus::Untried && Some(c.id) != exclude)
            .min_by_key(|c| (c.rank, c.id))
    };
    let this_id = candidate.map(|c| c.id);

    let outcome = match (event.kind, event.outcome) {
        (EventKind::VoicemailLeft, None) => Some(Outcome::Voicemail),
        (_, o) => o,
    };

    match outcome {
        Some(Outcome::Voicemail) => {
            wait_on(&mut out, name.clone(), default_follow_up, this_id);
            out.step(format!("Text {display}"), Some(now));
            match next_candidate(this_id) {
                Some(next) => out.step(
                    format!("Call {} if {display} hasn't replied", next.caregiver_name),
                    Some(default_follow_up),
                ),
                None => out.step(format!("Try {display} again"), Some(default_follow_up)),
            }
        }
        Some(Outcome::NoAnswer) => {
            let earlier_no_answers = prior_events
                .iter()
                .filter(|e| e.outcome == Some(Outcome::NoAnswer))
                .filter(|e| {
                    same_person(
                        e.contact_ref.as_deref(),
                        e.contact_name.as_deref(),
                        event.contact_ref.as_deref(),
                        event.contact_name.as_deref(),
                    )
                })
                .count();
            if earlier_no_answers >= 1 && candidate.is_some() {
                give_up_on_candidate(
                    &mut out,
                    candidates,
                    this_id,
                    CandidateStatus::NoResponse,
                    now,
                );
            } else {
                wait_on(&mut out, name.clone(), default_follow_up, this_id);
                out.step(format!("Call {display} again"), Some(default_follow_up));
                if let Some(next) = next_candidate(this_id) {
                    out.step(
                        format!("Or call {}", next.caregiver_name),
                        Some(default_follow_up),
                    );
                }
            }
        }
        Some(Outcome::ReachedNo) => {
            give_up_on_candidate(
                &mut out,
                candidates,
                this_id,
                CandidateStatus::Declined,
                now,
            );
        }
        Some(Outcome::ReachedYes) => {
            if let Some(id) = this_id {
                out.candidate_updates.push((id, CandidateStatus::Accepted));
            }
            out.status = Status::Working;
            out.waiting_on = None;
            out.follow_up_at = None;
            out.flagged = false;
            out.replace_rule_steps = true;
            out.step("Update the shift in WellSky", Some(now));
            out.step("Confirm with the client", Some(now));
            out.step("Close the ticket", None);
        }
        Some(Outcome::WillCallBack) => {
            let at = event
                .follow_up_at
                .unwrap_or(now + Duration::minutes(settings.callback_min));
            wait_on(&mut out, name.clone(), at, None);
            out.step(format!("Call {display} back"), Some(at));
        }
        Some(Outcome::WrongNumber) => {
            out.status = Status::Ready;
            out.waiting_on = None;
            out.follow_up_at = None;
            out.replace_rule_steps = true;
            out.step(format!("Find the right number for {display}"), Some(now));
            if let Some(next) = next_candidate(this_id) {
                out.step(
                    format!("Meanwhile, call {}", next.caregiver_name),
                    Some(now),
                );
            }
        }
        None => match event.kind {
            EventKind::ShiftChange => {
                out.status = Status::Working;
                out.waiting_on = None;
                out.follow_up_at = None;
                out.replace_rule_steps = true;
                out.step("Notify the client", Some(now));
                out.step("Notify the caregiver", Some(now));
                out.step("Update the shift in WellSky", None);
            }
            EventKind::TextOut => {
                wait_on(&mut out, name.clone(), default_follow_up, this_id);
                match next_candidate(this_id) {
                    Some(next) => out.step(
                        format!("Call {} if {display} hasn't replied", next.caregiver_name),
                        Some(default_follow_up),
                    ),
                    None => out.step(format!("Follow up with {display}"), Some(default_follow_up)),
                }
            }
            EventKind::TextIn | EventKind::CallIn => {
                // A reply came in, so it's your move.
                out.status = Status::Ready;
                out.waiting_on = None;
                out.follow_up_at = None;
                out.replace_rule_steps = true;
                out.step(format!("Reply to {display}"), Some(now));
            }
            EventKind::CallOut | EventKind::Note | EventKind::Email | EventKind::VoicemailLeft => {
                if out.status == Status::Open {
                    out.status = Status::Working;
                }
                if let Some(at) = event.follow_up_at {
                    out.follow_up_at = Some(at);
                    let text = event
                        .note
                        .as_deref()
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(|n| format!("Follow up: {n}"))
                        .unwrap_or_else(|| "Follow up".to_owned());
                    out.step(text, Some(at));
                }
            }
        },
    }

    // A next step said out loud is kept as well, after the rule's own steps.
    if let Some(spoken) = event
        .next_step
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let already = out
            .steps
            .iter()
            .any(|s| normalize_name(&s.text) == normalize_name(spoken));
        if !already {
            out.step(spoken.to_owned(), out.follow_up_at);
        }
    }

    out
}

fn wait_on(out: &mut RuleOutcome, name: Option<String>, at: DateTime<Utc>, candidate: Option<i64>) {
    out.status = Status::Blocked;
    out.waiting_on = name;
    out.follow_up_at = Some(at);
    out.replace_rule_steps = true;
    if let Some(id) = candidate {
        out.candidate_updates.push((id, CandidateStatus::Trying));
    }
}

/// Marks a caregiver as declined or not responding and moves on to the next
/// one, or flags the ticket when the list has run out.
fn give_up_on_candidate(
    out: &mut RuleOutcome,
    candidates: &[Candidate],
    this_id: Option<i64>,
    status: CandidateStatus,
    now: DateTime<Utc>,
) {
    if let Some(id) = this_id {
        out.candidate_updates.push((id, status));
    }
    out.status = Status::Ready;
    out.waiting_on = None;
    out.follow_up_at = None;
    out.replace_rule_steps = true;

    let next = candidates
        .iter()
        .filter(|c| c.status == CandidateStatus::Untried && Some(c.id) != this_id)
        .min_by_key(|c| (c.rank, c.id));
    match next {
        Some(next) => out.step(format!("Call {}", next.caregiver_name), Some(now)),
        None if candidates.is_empty() => out.step("Find another caregiver", Some(now)),
        None => {
            out.flagged = true;
            out.step("Widen the search", Some(now));
            out.step("Tell the client", Some(now));
            out.step("Escalate to on-call", Some(now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EventSource, TicketType};
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 16, 20, 0, 0).unwrap()
    }

    fn ticket(shift_in_hours: Option<i64>) -> Ticket {
        Ticket {
            id: 1,
            title: "Call-off: Thursday 8 AM".into(),
            ticket_type: TicketType::CallOff,
            client_ref: Some("C1".into()),
            client_name: Some("Ruth Alder".into()),
            shift_ref: None,
            shift_start: shift_in_hours.map(|h| now() + Duration::hours(h)),
            status: Status::Open,
            waiting_on: None,
            follow_up_at: None,
            priority: 0,
            flagged: false,
            opened_at: now() - Duration::hours(1),
            closed_at: None,
            outcome_note: None,
            caused_by: None,
            cause_note: None,
        }
    }

    fn cand(id: i64, name: &str, rank: i32, status: CandidateStatus) -> Candidate {
        Candidate {
            id,
            ticket_id: 1,
            caregiver_ref: Some(format!("CG{id}")),
            caregiver_name: name.into(),
            phone: None,
            rank,
            status,
        }
    }

    fn list() -> Vec<Candidate> {
        vec![
            cand(1, "Dana Pruitt", 1, CandidateStatus::Untried),
            cand(2, "Omar Fields", 2, CandidateStatus::Untried),
        ]
    }

    fn ev(kind: EventKind, who: &str, outcome: Option<Outcome>) -> NewEvent {
        NewEvent {
            ticket_id: 1,
            at: None,
            kind,
            contact_ref: None,
            contact_name: Some(who.into()),
            phone: None,
            outcome,
            note: None,
            source: EventSource::Manual,
            transcript: None,
            follow_up_at: None,
            next_step: None,
        }
    }

    fn logged(e: &NewEvent, id: i64) -> TicketEvent {
        TicketEvent {
            id,
            ticket_id: 1,
            at: now() - Duration::minutes(40),
            kind: e.kind,
            contact_ref: e.contact_ref.clone(),
            contact_name: e.contact_name.clone(),
            phone: None,
            outcome: e.outcome,
            note: None,
            source: e.source,
            transcript: None,
        }
    }

    #[test]
    fn voicemail_blocks_and_suggests_next_caregiver() {
        let rs = RuleSettings::default();
        let e = ev(EventKind::CallOut, "Dana Pruitt", Some(Outcome::Voicemail));
        let out = apply(&ticket(Some(24)), &list(), &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Blocked);
        assert_eq!(out.waiting_on.as_deref(), Some("Dana Pruitt"));
        assert_eq!(out.follow_up_at, Some(now() + Duration::minutes(30)));
        assert_eq!(out.candidate_updates, vec![(1, CandidateStatus::Trying)]);
        assert_eq!(out.steps[0].text, "Text Dana Pruitt");
        assert_eq!(
            out.steps[1].text,
            "Call Omar Fields if Dana Pruitt hasn't replied"
        );
        assert!(out.replace_rule_steps);
    }

    #[test]
    fn voicemail_follow_up_is_shorter_when_shift_is_soon() {
        let rs = RuleSettings::default();
        let e = ev(EventKind::VoicemailLeft, "Dana Pruitt", None);
        let out = apply(&ticket(Some(2)), &list(), &[], &e, now(), &rs);
        assert_eq!(out.follow_up_at, Some(now() + Duration::minutes(15)));
    }

    #[test]
    fn name_match_ignores_case_and_punctuation() {
        let rs = RuleSettings::default();
        let e = ev(
            EventKind::CallOut,
            "dana  pruitt.",
            Some(Outcome::Voicemail),
        );
        let out = apply(&ticket(None), &list(), &[], &e, now(), &rs);
        assert_eq!(out.candidate_updates, vec![(1, CandidateStatus::Trying)]);
    }

    #[test]
    fn second_no_answer_moves_to_next_candidate() {
        let rs = RuleSettings::default();
        let e = ev(EventKind::CallOut, "Dana Pruitt", Some(Outcome::NoAnswer));
        let first = apply(&ticket(None), &list(), &[], &e, now(), &rs);
        assert_eq!(first.status, Status::Blocked);

        let second = apply(&ticket(None), &list(), &[logged(&e, 1)], &e, now(), &rs);
        assert_eq!(second.status, Status::Ready);
        assert_eq!(
            second.candidate_updates,
            vec![(1, CandidateStatus::NoResponse)]
        );
        assert_eq!(second.steps[0].text, "Call Omar Fields");
    }

    #[test]
    fn decline_moves_on_and_flags_when_list_runs_out() {
        let rs = RuleSettings::default();
        let cands = vec![
            cand(1, "Dana Pruitt", 1, CandidateStatus::Declined),
            cand(2, "Omar Fields", 2, CandidateStatus::Untried),
        ];
        let e = ev(EventKind::CallOut, "Omar Fields", Some(Outcome::ReachedNo));
        let out = apply(&ticket(None), &cands, &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Ready);
        assert!(out.flagged);
        assert_eq!(out.candidate_updates, vec![(2, CandidateStatus::Declined)]);
        let texts: Vec<_> = out.steps.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Widen the search", "Tell the client", "Escalate to on-call"]
        );
    }

    #[test]
    fn yes_clears_the_wait_and_lists_wrap_up_steps() {
        let rs = RuleSettings::default();
        let mut t = ticket(None);
        t.status = Status::Blocked;
        t.waiting_on = Some("Dana Pruitt".into());
        t.follow_up_at = Some(now());
        let e = ev(EventKind::CallIn, "Dana Pruitt", Some(Outcome::ReachedYes));
        let out = apply(&t, &list(), &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Working);
        assert_eq!(out.waiting_on, None);
        assert_eq!(out.follow_up_at, None);
        assert_eq!(out.candidate_updates, vec![(1, CandidateStatus::Accepted)]);
        assert_eq!(out.steps[0].text, "Update the shift in WellSky");
    }

    #[test]
    fn will_call_back_uses_the_stated_time() {
        let rs = RuleSettings::default();
        let mut e = ev(
            EventKind::CallOut,
            "Lena Ortiz",
            Some(Outcome::WillCallBack),
        );
        let at = now() + Duration::hours(2);
        e.follow_up_at = Some(at);
        let out = apply(&ticket(None), &[], &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Blocked);
        assert_eq!(out.follow_up_at, Some(at));
        assert_eq!(out.steps[0].text, "Call Lena Ortiz back");
    }

    #[test]
    fn incoming_text_makes_ticket_ready() {
        let rs = RuleSettings::default();
        let mut t = ticket(None);
        t.status = Status::Blocked;
        let e = ev(EventKind::TextIn, "Dana Pruitt", None);
        let out = apply(&t, &list(), &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Ready);
        assert_eq!(out.steps[0].text, "Reply to Dana Pruitt");
    }

    #[test]
    fn shift_change_moves_to_working() {
        let rs = RuleSettings::default();
        let e = ev(EventKind::ShiftChange, "Omar Fields", None);
        let out = apply(&ticket(None), &list(), &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Working);
        assert_eq!(out.steps.len(), 3);
    }

    #[test]
    fn note_with_time_sets_follow_up_without_blocking() {
        let rs = RuleSettings::default();
        let mut e = ev(EventKind::Note, "", None);
        e.contact_name = None;
        e.note = Some("Family wants a call before 5".into());
        let at = now() + Duration::hours(1);
        e.follow_up_at = Some(at);
        let out = apply(&ticket(None), &[], &[], &e, now(), &rs);
        assert_eq!(out.status, Status::Working);
        assert_eq!(out.follow_up_at, Some(at));
        assert!(!out.replace_rule_steps);
        assert_eq!(out.steps[0].text, "Follow up: Family wants a call before 5");
    }

    #[test]
    fn closed_ticket_is_left_alone() {
        let rs = RuleSettings::default();
        let mut t = ticket(None);
        t.status = Status::Resolved;
        let e = ev(EventKind::CallOut, "Dana Pruitt", Some(Outcome::Voicemail));
        let out = apply(&t, &list(), &[], &e, now(), &rs);
        assert_eq!(out, RuleOutcome::keep(&t));
    }

    #[test]
    fn spoken_next_step_is_kept() {
        let rs = RuleSettings::default();
        let mut e = ev(EventKind::CallOut, "Dana Pruitt", Some(Outcome::Voicemail));
        e.next_step = Some("Ask the office about mileage".into());
        let out = apply(&ticket(None), &list(), &[], &e, now(), &rs);
        assert_eq!(
            out.steps.last().unwrap().text,
            "Ask the office about mileage"
        );
    }
}
