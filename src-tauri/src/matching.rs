//! Loose name matching, so a misheard or misspelled name still lands on the
//! right person and ticket.

use serde::{Deserialize, Serialize};
use strsim::jaro_winkler;

use crate::models::{Candidate, Ticket};
use crate::rules::normalize_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Caregiver,
    Client,
    Other,
}

/// Someone the tracker knows about, from tickets or the WellSky database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub person_ref: Option<String>,
    pub name: String,
    pub phone: Option<String>,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TicketMatch {
    pub ticket_id: i64,
    pub title: String,
    pub score: f64,
    pub reason: String,
}

const THRESHOLD: f64 = 0.88;

/// How well a spoken name fits a known name, from 0 to 1. A spoken first
/// name alone ("Dana") counts as a match for "Dana Pruitt".
pub fn name_score(spoken: &str, known: &str) -> f64 {
    let spoken = normalize_name(spoken);
    let known = normalize_name(known);
    if spoken.is_empty() || known.is_empty() {
        return 0.0;
    }
    if spoken == known {
        return 1.0;
    }
    let full = jaro_winkler(&spoken, &known);
    let spoken_words: Vec<&str> = spoken.split(' ').collect();
    let known_words: Vec<&str> = known.split(' ').collect();
    // Every spoken word must fit some word of the known name.
    let words = spoken_words
        .iter()
        .map(|s| {
            known_words
                .iter()
                .map(|k| jaro_winkler(s, k))
                .fold(0.0, f64::max)
        })
        .fold(1.0, f64::min);
    // A first name alone is a little less sure than a full name.
    let words = if spoken_words.len() < known_words.len() {
        words * 0.97
    } else {
        words
    };
    full.max(words)
}

/// The best fitting person for a spoken name, if any fits well enough.
pub fn best_person<'a>(spoken: &str, people: &'a [Person]) -> Option<(&'a Person, f64)> {
    people
        .iter()
        .map(|p| (p, name_score(spoken, &p.name)))
        .filter(|(_, s)| *s >= THRESHOLD * 0.97)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// Finds known people mentioned anywhere in a sentence.
pub fn people_in_text<'a>(text: &str, people: &'a [Person]) -> Vec<(&'a Person, f64)> {
    let words: Vec<String> = normalize_name(text).split(' ').map(str::to_owned).collect();
    let mut found: Vec<(&Person, f64)> = Vec::new();
    for person in people {
        let n = normalize_name(&person.name).split(' ').count().max(1);
        let mut best = 0.0_f64;
        // Try every run of one to n words.
        for len in 1..=n {
            for window in words.windows(len) {
                let phrase = window.join(" ");
                if phrase.len() < 3 {
                    continue;
                }
                best = best.max(name_score(&phrase, &person.name));
            }
        }
        if best >= THRESHOLD {
            found.push((person, best));
        }
    }
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found
}

/// Ranks open tickets for a memo that mentions `contact` and/or `client`.
pub fn suggest_tickets(
    contact: Option<&str>,
    client: Option<&str>,
    tickets: &[Ticket],
    candidates: &[Candidate],
) -> Vec<TicketMatch> {
    let mut out: Vec<TicketMatch> = Vec::new();
    for t in tickets {
        let mut score: f64 = 0.0;
        let mut reasons: Vec<String> = Vec::new();
        if let (Some(spoken), Some(name)) = (client, t.client_name.as_deref()) {
            let s = name_score(spoken, name);
            if s >= THRESHOLD {
                score += s;
                reasons.push(format!("client {name}"));
            }
        }
        if let Some(spoken) = contact {
            // The contact may be on the call list, or may be the client or
            // family calling about the client.
            let on_list = candidates
                .iter()
                .filter(|c| c.ticket_id == t.id)
                .map(|c| (c, name_score(spoken, &c.caregiver_name)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((c, s)) = on_list.filter(|(_, s)| *s >= THRESHOLD) {
                score += s;
                reasons.push(format!("{} is on the call list", c.caregiver_name));
            } else if let Some(name) = t.client_name.as_deref() {
                let s = name_score(spoken, name);
                if s >= THRESHOLD && client.is_none() {
                    score += s;
                    reasons.push(format!("client {name}"));
                }
            }
            if let Some(waiting) = t.waiting_on.as_deref() {
                if name_score(spoken, waiting) >= THRESHOLD {
                    score += 0.5;
                    reasons.push(format!("waiting on {waiting}"));
                }
            }
        }
        if score > 0.0 {
            out.push(TicketMatch {
                ticket_id: t.id,
                title: t.title.clone(),
                score,
                reason: reasons.join(", "),
            });
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CandidateStatus, Status, TicketType};
    use chrono::Utc;

    fn person(name: &str, role: Role) -> Person {
        Person {
            person_ref: None,
            name: name.into(),
            phone: None,
            role,
        }
    }

    #[test]
    fn misheard_names_still_match() {
        assert!(name_score("Dana Pruit", "Dana Pruitt") > 0.95);
        assert!(name_score("dana", "Dana Pruitt") >= THRESHOLD);
        assert!(name_score("Omar", "Dana Pruitt") < THRESHOLD);
    }

    #[test]
    fn finds_people_in_a_sentence() {
        let people = vec![
            person("Dana Pruitt", Role::Caregiver),
            person("Omar Fields", Role::Caregiver),
            person("Ruth Alder", Role::Client),
        ];
        let found = people_in_text(
            "Called Dana at 2:15 about Mrs. Alder's Thursday shift, left voicemail",
            &people,
        );
        let names: Vec<_> = found.iter().map(|(p, _)| p.name.as_str()).collect();
        assert!(names.contains(&"Dana Pruitt"));
        assert!(names.contains(&"Ruth Alder"));
        assert!(!names.contains(&"Omar Fields"));
    }

    #[test]
    fn ticket_suggestions_prefer_call_list_and_client() {
        let now = Utc::now();
        let mk = |id, title: &str, client: &str| Ticket {
            id,
            title: title.into(),
            ticket_type: TicketType::CallOff,
            client_ref: None,
            client_name: Some(client.into()),
            shift_ref: None,
            shift_start: None,
            status: Status::Blocked,
            waiting_on: None,
            follow_up_at: None,
            priority: 0,
            flagged: false,
            opened_at: now,
            closed_at: None,
            outcome_note: None,
            caused_by: None,
            cause_note: None,
        };
        let tickets = vec![
            mk(1, "Alder Thursday", "Ruth Alder"),
            mk(2, "Basu Friday", "Vik Basu"),
        ];
        let cands = vec![Candidate {
            id: 1,
            ticket_id: 2,
            caregiver_ref: None,
            caregiver_name: "Dana Pruitt".into(),
            phone: None,
            rank: 1,
            status: CandidateStatus::Untried,
        }];
        let m = suggest_tickets(Some("Dana"), None, &tickets, &cands);
        assert_eq!(m[0].ticket_id, 2);
        let m = suggest_tickets(Some("Dana"), Some("Ruth Alder"), &tickets, &cands);
        assert_eq!(m.len(), 2);
        let m = suggest_tickets(Some("Nobody Known"), None, &tickets, &cands);
        assert!(m.is_empty());
    }
}
