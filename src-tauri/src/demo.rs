//! Made-up sample tickets for trying the app and for screenshots. None of
//! these names belong to real clients or caregivers.

use chrono::{DateTime, Duration, Utc};

use crate::db::Store;
use crate::error::AppResult;
use crate::models::*;
use crate::rules::RuleSettings;

fn cands(names: &[&str]) -> Vec<NewCandidate> {
    names
        .iter()
        .enumerate()
        .map(|(i, n)| NewCandidate {
            caregiver_ref: Some(format!("DEMO-CG-{}", n.len() * 10 + i)),
            caregiver_name: (*n).to_owned(),
            phone: Some(format!("(512) 555-01{:02}", 10 + i * 7 + n.len())),
        })
        .collect()
}

struct Log<'a> {
    store: &'a Store,
    now: DateTime<Utc>,
    rules: RuleSettings,
}

impl Log<'_> {
    #[allow(clippy::too_many_arguments)]
    fn add(
        &self,
        ticket_id: i64,
        minutes_ago: i64,
        kind: EventKind,
        who: Option<&str>,
        outcome: Option<Outcome>,
        note: Option<&str>,
        source: EventSource,
        transcript: Option<&str>,
        follow_up_in: Option<i64>,
    ) -> AppResult<()> {
        let at = self.now - Duration::minutes(minutes_ago);
        let event = NewEvent {
            ticket_id,
            at: Some(at),
            kind,
            contact_ref: None,
            contact_name: who.map(str::to_owned),
            phone: None,
            outcome,
            note: note.map(str::to_owned),
            source,
            transcript: transcript.map(str::to_owned),
            follow_up_at: follow_up_in.map(|m| self.now + Duration::minutes(m)),
            next_step: None,
        };
        // Rules run as if the entry was made when it happened.
        self.store.log_event(&event, at, &self.rules)?;
        Ok(())
    }
}

/// Fills an empty store with sample tickets around `now`.
pub fn seed(store: &Store, now: DateTime<Utc>) -> AppResult<()> {
    use EventKind::*;
    use EventSource::*;
    use Outcome::*;

    let log = Log {
        store,
        now,
        rules: RuleSettings::default(),
    };
    let ticket = |title: &str,
                  ty: TicketType,
                  client: &str,
                  shift_in_min: Option<i64>,
                  names: &[&str],
                  opened_ago: i64| {
        store.create_ticket(
            &NewTicket {
                title: title.into(),
                ticket_type: ty,
                client_ref: Some(format!("DEMO-CL-{}", client.len())),
                client_name: Some(client.into()),
                shift_ref: None,
                shift_start: shift_in_min.map(|m| now + Duration::minutes(m)),
                priority: 0,
                candidates: cands(names),
                caused_by: None,
                cause_note: None,
            },
            now - Duration::minutes(opened_ago),
        )
    };

    // Overdue: texted a caregiver, no reply.
    let t = ticket(
        "Mileage question from Priya Nair",
        TicketType::CaregiverIssue,
        "Mae Ito",
        None,
        &[],
        120,
    )?;
    log.add(
        t.id,
        50,
        TextOut,
        Some("Priya Nair"),
        None,
        Some("Asked for her mileage log from last week"),
        Manual,
        None,
        None,
    )?;

    // Ready and flagged: the call list ran out for a shift today.
    let t = ticket(
        "Call-off: today 4 PM, Vik Basu",
        TicketType::CallOff,
        "Vik Basu",
        Some(80),
        &["Lena Ortiz", "Sam Whitaker"],
        75,
    )?;
    log.add(
        t.id,
        60,
        CallOut,
        Some("Lena Ortiz"),
        Some(ReachedNo),
        Some("Has a class until 6"),
        Manual,
        None,
        None,
    )?;
    log.add(
        t.id,
        45,
        CallOut,
        Some("Sam Whitaker"),
        Some(NoAnswer),
        None,
        Manual,
        None,
        None,
    )?;
    log.add(
        t.id,
        20,
        CallOut,
        Some("Sam Whitaker"),
        Some(NoAnswer),
        None,
        Manual,
        None,
        None,
    )?;

    // Ready: new client, nothing logged yet.
    let t = ticket(
        "New client start: Harold Greene, Monday",
        TicketType::NewClient,
        "Harold Greene",
        Some(5420),
        &[],
        30,
    )?;
    store.add_step(
        t.id,
        "Match a caregiver for Mon/Wed/Fri mornings",
        None,
        StepMaker::User,
    )?;
    store.add_step(t.id, "Send the welcome packet", None, StepMaker::User)?;

    // Blocked: voicemail logged by voice memo.
    let t = ticket(
        "Call-off: Friday 8 AM, Ruth Alder",
        TicketType::CallOff,
        "Ruth Alder",
        Some(1040),
        &["Dana Pruitt", "Omar Fields", "Keisha Lamb"],
        40,
    )?;
    log.add(
        t.id,
        25,
        CallOut,
        Some("Dana Pruitt"),
        Some(Voicemail),
        Some("Left voicemail about Friday 8 AM"),
        Voice,
        Some("Called Dana Pruitt about Mrs. Alder's Friday shift, left voicemail, try Omar next."),
        None,
    )?;

    // Blocked: waiting on a call back.
    let t = ticket(
        "Open shift: Saturday overnight, Ed Marsh",
        TicketType::CallOff,
        "Ed Marsh",
        Some(3320),
        &["Keisha Lamb", "Rosa Delgado"],
        90,
    )?;
    log.add(
        t.id,
        15,
        CallOut,
        Some("Keisha Lamb"),
        Some(WillCallBack),
        Some("Checking with her family first"),
        Manual,
        None,
        Some(110),
    )?;

    // Blocked: texted, short follow-up.
    let t = ticket(
        "Call-off: Friday 9 AM, Joan Pike",
        TicketType::CallOff,
        "Joan Pike",
        Some(1100),
        &["Omar Fields", "Rosa Delgado"],
        35,
    )?;
    log.add(
        t.id,
        10,
        TextOut,
        Some("Omar Fields"),
        None,
        Some("Asked if he can take Friday 9 to 1"),
        Manual,
        None,
        None,
    )?;

    // Working: shift moved, telling everyone.
    let t = ticket(
        "Schedule change: Mae Ito to Tue/Thu",
        TicketType::ScheduleChange,
        "Mae Ito",
        Some(5480),
        &[],
        200,
    )?;
    log.add(
        t.id,
        30,
        CallIn,
        Some("Mae Ito"),
        None,
        Some("Wants Tue/Thu instead of Mon/Wed from next week"),
        Manual,
        None,
        None,
    )?;
    log.add(
        t.id,
        12,
        ShiftChange,
        Some("Rosa Delgado"),
        None,
        Some("Moved Mon/Wed 9 to 1 to Tue/Thu 9 to 1, same caregiver"),
        Manual,
        None,
        None,
    )?;

    // Working: family asked for a call before 5.
    let t = ticket(
        "Ted Brooks' daughter wants a call",
        TicketType::ClientIssue,
        "Ted Brooks",
        None,
        &[],
        60,
    )?;
    log.add(
        t.id,
        55,
        Note,
        None,
        None,
        Some("Daughter wants a call before 5 about the new aide"),
        Manual,
        None,
        Some(140),
    )?;

    // Resolved earlier today.
    let t = ticket(
        "Call-off: today 10 AM, Ruth Alder",
        TicketType::CallOff,
        "Ruth Alder",
        Some(-280),
        &["Omar Fields"],
        330,
    )?;
    log.add(
        t.id,
        320,
        CallOut,
        Some("Omar Fields"),
        Some(ReachedYes),
        None,
        Manual,
        None,
        None,
    )?;
    store.set_status(
        t.id,
        Status::Resolved,
        Some("Covered by Omar Fields".into()),
        now - Duration::minutes(300),
    )?;

    // Working: someone said yes and the shift is already in WellSky.
    let t = ticket(
        "Call-off: tomorrow 7 AM, Lou Grant",
        TicketType::CallOff,
        "Lou Grant",
        Some(980),
        &["Keisha Lamb", "Rosa Delgado"],
        95,
    )?;
    log.add(
        t.id,
        80,
        CallOut,
        Some("Keisha Lamb"),
        Some(ReachedNo),
        Some("Has her own appointment"),
        Manual,
        None,
        None,
    )?;
    log.add(
        t.id,
        40,
        CallOut,
        Some("Rosa Delgado"),
        Some(ReachedYes),
        Some("Can do 7 to 11"),
        Manual,
        None,
        None,
    )?;
    tick(store, t.id, "tell_client", now - Duration::minutes(25))?;

    // Plans already under way on the other tickets.
    for ticket in store.active_tickets()? {
        let done: &[(&str, i64)] = match ticket.title.as_str() {
            "Mileage question from Priya Nair" => &[("hear", 100)],
            "New client start: Harold Greene, Monday" => &[("care_plan", 240)],
            "Ted Brooks' daughter wants a call" => &[("hear", 55)],
            "Schedule change: Mae Ito to Tue/Thu" => &[("cover", 12)],
            _ => &[],
        };
        for (key, ago) in done {
            tick(store, ticket.id, key, now - Duration::minutes(*ago))?;
        }
    }

    cascade(store, &log, now)?;
    holiday(store, &log, now)?;
    Ok(())
}

/// Marks a plan step as of `at`, found by its words.
fn mark(
    store: &Store,
    ticket_id: i64,
    text: &str,
    how: PlanMark,
    at: DateTime<Utc>,
) -> AppResult<()> {
    let step = store
        .detail(ticket_id)?
        .plan
        .into_iter()
        .find(|s| s.text == text)
        .expect("demo step");
    store.set_plan_step(step.id, how, at)?;
    Ok(())
}

/// The holiday case: a 24-hour client wants two caregivers on every 12-hour
/// shift from Christmas Eve. One former caregiver takes a double, a second is
/// pulled from her regular client, a cancellation frees a third, and a family
/// going away frees a fourth, who is also offered to two other open shifts.
/// The last calls went to voicemail, so the plan jumps ahead to alerting the
/// family.
fn holiday(store: &Store, log: &Log<'_>, now: DateTime<Utc>) -> AppResult<()> {
    use EventKind::*;
    use EventSource::*;
    use Outcome::*;
    let ago = |m: i64| now - Duration::minutes(m);
    let rules = RuleSettings::default();
    let case = |title: &str, ty: TicketType, client: &str, shift: Option<i64>, opened: i64| {
        store.create_ticket(
            &NewTicket {
                title: title.into(),
                ticket_type: ty,
                client_ref: Some(format!("DEMO-CL-{}", client.len() + 40)),
                client_name: Some(client.into()),
                shift_ref: None,
                shift_start: shift.map(|m| now + Duration::minutes(m)),
                priority: 1,
                candidates: vec![],
                caused_by: None,
                cause_note: None,
            },
            ago(opened),
        )
    };
    let called = |id: i64, minutes_ago: i64, who: &str, outcome: Outcome, note: Option<&str>| {
        log.add(
            id,
            minutes_ago,
            CallOut,
            Some(who),
            Some(outcome),
            note,
            Manual,
            None,
            None,
        )
    };
    let others: Vec<i64> = store
        .active_tickets()?
        .into_iter()
        .filter(|t| t.title == "Call-off: Friday 8 AM, Ruth Alder" || t.title.ends_with("Ed Marsh"))
        .map(|t| t.id)
        .collect();

    // Christmas Eve 7 AM, a week out.
    let carol = case(
        "Double coverage Dec 24 to 27, Carol Webb",
        TicketType::ScheduleChange,
        "Carol Webb",
        Some(9620),
        185,
    )?;
    mark(
        store,
        carol.id,
        "Confirm the hours with the family",
        PlanMark::Done,
        ago(175),
    )?;

    store.add_plan_step(carol.id, "Call Maria Ortiz")?;
    called(
        carol.id,
        160,
        "Maria Ortiz",
        ReachedYes,
        Some("Dec 25 day and night"),
    )?;

    store.add_plan_step(carol.id, "Call Keisha Lamb")?;
    store.fork(
        carol.id,
        &Fork {
            caregiver_name: "Keisha Lamb".into(),
            caregiver_ref: Some("DEMO-CG-K".into()),
            from_client_name: "Ann Lowe".into(),
            from_client_ref: Some("DEMO-CL-AL".into()),
            shift_start: Some(now + Duration::minutes(12500)),
            shift_ref: None,
            note: Some("Dec 26 day".into()),
        },
        ago(140),
        &rules,
    )?;

    // A cancellation frees Dana.
    let nora = case(
        "No care Sat Dec 26, Nora Quinn",
        TicketType::ClientPause,
        "Nora Quinn",
        Some(12500),
        120,
    )?;
    mark(
        store,
        nora.id,
        "Confirm with the family",
        PlanMark::Done,
        ago(118),
    )?;
    mark(
        store,
        nora.id,
        "Tell the caregiver",
        PlanMark::Done,
        ago(110),
    )?;
    store.offer(
        nora.id,
        &Offer {
            caregiver_name: "Dana Pruitt".into(),
            to_tickets: vec![carol.id],
        },
        ago(105),
    )?;
    called(
        carol.id,
        95,
        "Dana Pruitt",
        ReachedYes,
        Some("Dec 26 night"),
    )?;

    // A family away for the week, passed on by their caregiver and trusted
    // without the usual call back, frees Tasha for three open cases.
    let walter = case(
        "Family away Dec 18 to 27, Walter Kim",
        TicketType::ClientPause,
        "Walter Kim",
        Some(1000),
        75,
    )?;
    mark(
        store,
        walter.id,
        "Confirm with the family",
        PlanMark::Skipped,
        ago(72),
    )?;
    mark(
        store,
        walter.id,
        "Tell the caregiver",
        PlanMark::Done,
        ago(72),
    )?;
    let mut to = vec![carol.id];
    to.extend(&others);
    store.offer(
        walter.id,
        &Offer {
            caregiver_name: "Tasha Reed".into(),
            to_tickets: to,
        },
        ago(70),
    )?;
    called(
        carol.id,
        55,
        "Tasha Reed",
        ReachedYes,
        Some("Dec 27 day and night"),
    )?;

    // The rest of the list went to voicemail; jump ahead to the family.
    store.add_plan_step(carol.id, "Call Omar Fields")?;
    called(carol.id, 40, "Omar Fields", Voicemail, None)?;
    store.add_plan_step(carol.id, "Call Sam Whitaker")?;
    called(carol.id, 32, "Sam Whitaker", Voicemail, None)?;
    mark(store, carol.id, "Alert the family", PlanMark::Jump, ago(20))?;
    Ok(())
}

/// Marks a ticket's plan stage done as of `at`.
fn tick(store: &Store, ticket_id: i64, key: &str, at: DateTime<Utc>) -> AppResult<()> {
    if let Some(step) = store
        .detail(ticket_id)?
        .plan
        .into_iter()
        .find(|s| s.key == key)
    {
        store.set_plan_step(step.id, PlanMark::Done, at)?;
    }
    Ok(())
}

/// A call-off that took two moves to cover: Tomas left Frank Dunn to cover
/// Gloria Chen, Aisha left Betty Shaw to cover Frank, and Betty's 5 PM is
/// still open.
fn cascade(store: &Store, log: &Log<'_>, now: DateTime<Utc>) -> AppResult<()> {
    use EventKind::*;
    use EventSource::*;
    use Outcome::*;
    let ago = |m: i64| now - Duration::minutes(m);
    let rules = RuleSettings::default();
    // Ticks off what was done before a ticket was closed.
    let finish = |id: i64, at: DateTime<Utc>| -> AppResult<()> {
        for step in store
            .detail(id)?
            .steps
            .iter()
            .filter(|s| s.done_at.is_none())
        {
            store.set_step_done(step.id, true, at)?;
        }
        Ok(())
    };

    let gloria = store.create_ticket(
        &NewTicket {
            title: "Call-off: today 3 PM, Gloria Chen".into(),
            ticket_type: TicketType::CallOff,
            client_ref: Some("DEMO-CL-G".into()),
            client_name: Some("Gloria Chen".into()),
            shift_ref: None,
            shift_start: Some(now + Duration::minutes(20)),
            priority: 1,
            candidates: cands(&["Nina Park", "Owen Lee"]),
            caused_by: None,
            cause_note: None,
        },
        ago(220),
    )?;
    log.add(
        gloria.id,
        210,
        CallOut,
        Some("Nina Park"),
        Some(ReachedNo),
        Some("Out of town"),
        Manual,
        None,
        None,
    )?;
    log.add(
        gloria.id,
        200,
        CallOut,
        Some("Owen Lee"),
        Some(ReachedNo),
        None,
        Manual,
        None,
        None,
    )?;
    let frank = store.fork(
        gloria.id,
        &Fork {
            caregiver_name: "Tomas Reyes".into(),
            caregiver_ref: Some("DEMO-CG-T".into()),
            from_client_name: "Frank Dunn".into(),
            from_client_ref: Some("DEMO-CL-F".into()),
            shift_start: Some(now + Duration::minutes(20)),
            shift_ref: None,
            note: Some("Gloria needs someone she knows".into()),
        },
        ago(185),
        &rules,
    )?;
    finish(gloria.id, ago(181))?;
    store.set_status(
        gloria.id,
        Status::Resolved,
        Some("Covered by Tomas Reyes".into()),
        ago(180),
    )?;

    log.add(
        frank.id,
        170,
        CallOut,
        Some("Joy Kim"),
        Some(ReachedNo),
        Some("Already on a double"),
        Manual,
        None,
        None,
    )?;
    let betty = store.fork(
        frank.id,
        &Fork {
            caregiver_name: "Aisha Grant".into(),
            caregiver_ref: Some("DEMO-CG-A".into()),
            from_client_name: "Betty Shaw".into(),
            from_client_ref: Some("DEMO-CL-B".into()),
            shift_start: Some(now + Duration::minutes(140)),
            shift_ref: None,
            note: None,
        },
        ago(135),
        &rules,
    )?;
    finish(frank.id, ago(131))?;
    store.set_status(
        frank.id,
        Status::Resolved,
        Some("Covered by Aisha Grant".into()),
        ago(130),
    )?;

    log.add(
        betty.id,
        100,
        CallOut,
        Some("Dana Holt"),
        Some(Voicemail),
        Some("Asked her to call back about 5 PM"),
        Voice,
        Some("Left Dana Holt a voicemail about Betty Shaw's 5 PM, check back in a bit."),
        Some(10),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_fills_every_column() {
        let store = Store::open_in_memory().unwrap();
        let now = Utc::now();
        seed(&store, now).unwrap();
        let b = store.board(now).unwrap();
        assert!(!b.overdue.is_empty(), "overdue");
        assert!(!b.ready.is_empty(), "ready");
        assert!(!b.blocked.is_empty(), "blocked");
        assert!(!b.working.is_empty(), "working");
        assert!(b.ready.iter().any(|c| c.ticket.flagged));
        let linked = store
            .active_tickets()
            .unwrap()
            .into_iter()
            .filter(|t| t.caused_by.is_some())
            .count();
        assert!(linked >= 1, "a cascade");
        // Every open ticket has a plan, and some are partly done.
        let board = store.plans(now).unwrap();
        let lanes = &board.lanes;
        assert!(lanes.iter().all(|l| !l.plan.is_empty()));
        // The holiday case links five other cases to it or through it.
        assert!(board.links.len() >= 5, "{:?}", board.links.len());
        assert!(lanes
            .iter()
            .any(|l| l.plan.iter().filter(|s| s.done_at.is_some()).count() >= 2));
    }
}
