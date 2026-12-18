//! Plain data types shared by the database, the rules and the front end.
//!
//! Times are stored and sent as UTC. The front end shows them in local time.

use chrono::{DateTime, Utc};
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::{Deserialize, Serialize};

/// Declares an enum that is stored in SQLite and sent to the front end as a
/// snake_case string.
macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some($name::$variant),)+ _ => None }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(ToSqlOutput::from(self.as_str()))
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                let text = value.as_str()?;
                $name::parse(text).ok_or_else(|| FromSqlError::Other(
                    format!("unknown {} value: {text}", stringify!($name)).into(),
                ))
            }
        }
    };
}

string_enum!(
    /// What kind of case a ticket is.
    TicketType {
        CallOff => "call_off",
        NewClient => "new_client",
        ScheduleChange => "schedule_change",
        CaregiverIssue => "caregiver_issue",
        ClientIssue => "client_issue",
        ClientPause => "client_pause",
        Other => "other",
    }
);

string_enum!(
    /// Where a ticket stands.
    Status {
        Open => "open",
        Working => "working",
        Blocked => "blocked",
        Ready => "ready",
        Resolved => "resolved",
        Cancelled => "cancelled",
    }
);

impl Status {
    pub fn is_closed(self) -> bool {
        matches!(self, Status::Resolved | Status::Cancelled)
    }
}

string_enum!(
    /// One entry in a ticket's activity log.
    EventKind {
        CallOut => "call_out",
        CallIn => "call_in",
        TextOut => "text_out",
        TextIn => "text_in",
        VoicemailLeft => "voicemail_left",
        ShiftChange => "shift_change",
        Email => "email",
        Note => "note",
    }
);

string_enum!(
    /// How a call or text went.
    Outcome {
        ReachedYes => "reached_yes",
        ReachedNo => "reached_no",
        Voicemail => "voicemail",
        NoAnswer => "no_answer",
        WillCallBack => "will_call_back",
        WrongNumber => "wrong_number",
    }
);

string_enum!(
    /// How an event got into the log.
    EventSource {
        Manual => "manual",
        Voice => "voice",
        CallRecording => "call_recording",
        Import => "import",
    }
);

string_enum!(
    /// Where a caregiver on a ticket's call list stands.
    CandidateStatus {
        Untried => "untried",
        Trying => "trying",
        Declined => "declined",
        Accepted => "accepted",
        NoResponse => "no_response",
    }
);

string_enum!(
    /// Who added a next step.
    StepMaker {
        Rule => "rule",
        User => "user",
        Ai => "ai",
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ticket {
    pub id: i64,
    pub title: String,
    pub ticket_type: TicketType,
    pub client_ref: Option<String>,
    pub client_name: Option<String>,
    pub shift_ref: Option<String>,
    pub shift_start: Option<DateTime<Utc>>,
    pub status: Status,
    pub waiting_on: Option<String>,
    pub follow_up_at: Option<DateTime<Utc>>,
    pub priority: i32,
    pub flagged: bool,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub outcome_note: Option<String>,
    /// The ticket whose fix opened this one, e.g. a caregiver was moved
    /// from this client to cover the other. Draws the cascade in the flow view.
    #[serde(default)]
    pub caused_by: Option<i64>,
    /// How the earlier ticket led to this one.
    #[serde(default)]
    pub cause_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TicketEvent {
    pub id: i64,
    pub ticket_id: i64,
    pub at: DateTime<Utc>,
    pub kind: EventKind,
    pub contact_ref: Option<String>,
    pub contact_name: Option<String>,
    pub phone: Option<String>,
    pub outcome: Option<Outcome>,
    pub note: Option<String>,
    pub source: EventSource,
    /// Text of a voice memo or recorded call. Cleared after the retention period.
    pub transcript: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub id: i64,
    pub ticket_id: i64,
    pub caregiver_ref: Option<String>,
    pub caregiver_name: String,
    pub phone: Option<String>,
    pub rank: i32,
    pub status: CandidateStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextStep {
    pub id: i64,
    pub ticket_id: i64,
    pub text: String,
    pub due_at: Option<DateTime<Utc>>,
    pub done_at: Option<DateTime<Utc>>,
    pub made_by: StepMaker,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCandidate {
    pub caregiver_ref: Option<String>,
    pub caregiver_name: String,
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTicket {
    pub title: String,
    pub ticket_type: TicketType,
    pub client_ref: Option<String>,
    pub client_name: Option<String>,
    pub shift_ref: Option<String>,
    pub shift_start: Option<DateTime<Utc>>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub candidates: Vec<NewCandidate>,
    #[serde(default)]
    pub caused_by: Option<i64>,
    #[serde(default)]
    pub cause_note: Option<String>,
}

/// Moving a caregiver off another client's shift to fix a ticket. The fix is
/// logged on that ticket and the shift left behind gets a ticket of its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fork {
    pub caregiver_name: String,
    pub caregiver_ref: Option<String>,
    pub from_client_name: String,
    pub from_client_ref: Option<String>,
    /// When the shift that now needs someone starts.
    pub shift_start: Option<DateTime<Utc>>,
    pub shift_ref: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewEvent {
    pub ticket_id: i64,
    /// When it happened. Defaults to now.
    pub at: Option<DateTime<Utc>>,
    pub kind: EventKind,
    pub contact_ref: Option<String>,
    pub contact_name: Option<String>,
    pub phone: Option<String>,
    pub outcome: Option<Outcome>,
    pub note: Option<String>,
    #[serde(default = "manual_source")]
    pub source: EventSource,
    pub transcript: Option<String>,
    /// A follow-up time that was said out loud ("call me back at 4").
    pub follow_up_at: Option<DateTime<Utc>>,
    /// A next step that was said out loud ("try Juan next").
    pub next_step: Option<String>,
}

fn manual_source() -> EventSource {
    EventSource::Manual
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketDetail {
    pub ticket: Ticket,
    pub events: Vec<TicketEvent>,
    pub candidates: Vec<Candidate>,
    pub steps: Vec<NextStep>,
    /// The ticket this one came from and the ones it led to, oldest first.
    #[serde(default)]
    pub related: Vec<Ticket>,
    /// The ticket's plan, in order.
    #[serde(default)]
    pub plan: Vec<PlanStep>,
    /// Arrows into and out of this ticket's plan from other cases.
    #[serde(default)]
    pub links: Vec<PlanLink>,
}

/// One stage of a ticket's plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanStep {
    pub id: i64,
    pub ticket_id: i64,
    pub position: i64,
    /// A short name the app matches on, such as "cover" or "wellsky".
    pub key: String,
    pub text: String,
    pub done_at: Option<DateTime<Utc>>,
    pub skipped: bool,
    /// What finished it, such as "Dana Holt said yes".
    pub note: Option<String>,
}

impl PlanStep {
    pub fn is_open(&self) -> bool {
        self.done_at.is_none() && !self.skipped
    }
}

/// How a plan stage changes when you press it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanMark {
    Done,
    Skipped,
    Open,
    /// Make this the step you're on, skipping the open ones before it.
    Jump,
}

/// An arrow from a step in one case to a step in another, such as a caregiver
/// who frees up in one case and is asked to cover in the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanLink {
    pub from_step: i64,
    pub to_step: i64,
    pub from_ticket: i64,
    pub to_ticket: i64,
    pub from_client: Option<String>,
    pub to_client: Option<String>,
    pub from_text: String,
    pub to_text: String,
}

/// Every open case's plan, and the arrows between them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanBoard {
    pub lanes: Vec<PlanLane>,
    pub links: Vec<PlanLink>,
}

/// A caregiver who is free to take shifts in other cases.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub caregiver_name: String,
    /// The open cases to ask them about.
    pub to_tickets: Vec<i64>,
}

/// One row of the plans view: an open ticket, its plan and what to do now.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanLane {
    pub ticket: Ticket,
    pub column: Column,
    pub plan: Vec<PlanStep>,
    /// The ticket's open next steps, soonest first.
    pub actions: Vec<NextStep>,
    pub last_event: Option<TicketEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Overdue,
    Ready,
    Blocked,
    Working,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardCard {
    pub ticket: Ticket,
    pub column: Column,
    pub last_event: Option<TicketEvent>,
    pub next_step: Option<NextStep>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Board {
    pub overdue: Vec<BoardCard>,
    pub ready: Vec<BoardCard>,
    pub blocked: Vec<BoardCard>,
    pub working: Vec<BoardCard>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_round_trip_as_text() {
        for kind in EventKind::ALL {
            assert_eq!(EventKind::parse(kind.as_str()), Some(*kind));
        }
        for status in Status::ALL {
            assert_eq!(Status::parse(status.as_str()), Some(*status));
        }
        assert_eq!(Outcome::parse("nope"), None);
    }

    #[test]
    fn enums_serialize_as_snake_case() {
        let json = serde_json::to_string(&Outcome::WillCallBack).unwrap();
        assert_eq!(json, "\"will_call_back\"");
        let kind: EventKind = serde_json::from_str("\"voicemail_left\"").unwrap();
        assert_eq!(kind, EventKind::VoicemailLeft);
    }
}
