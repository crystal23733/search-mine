use super::{AdminError, nickname_prefix};
use liar_admin_protocol::{
    JobName, JobRunView, JobStatus, LiveMatchView, LiveMatchesView, LiveParticipant, MatchPlayer,
    PlayerKind, RunOutcome,
};
use liar_ops_protocol::live::{LIVE_PAGE_SIZE, LiveMatch, LiveMatches};
use std::collections::HashMap;
use uuid::Uuid;

/// What an operator typed into the search box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchTerm {
    /// An account or a match. A nickname cannot look like one: it has no dashes and is shorter.
    Id(Uuid),
    NicknamePrefix(String),
}
impl SearchTerm {
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        match Uuid::try_parse(value.trim()) {
            Ok(id) => Ok(Self::Id(id)),
            Err(_) => nickname_prefix(value).map(Self::NicknamePrefix),
        }
    }
}

/// The last row of a page. Both parts are needed because names may repeat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchCursor {
    pub id: Uuid,
    pub nickname_key: String,
}
impl SearchCursor {
    const ID: usize = 36;

    pub fn encode(&self) -> String {
        format!("{}{}", self.id.hyphenated(), self.nickname_key)
    }
    pub fn parse(value: &str) -> Result<Self, AdminError> {
        let (id, key) = value
            .split_at_checked(Self::ID)
            .filter(|(_, key)| (1..=512).contains(&key.len()) && !key.contains('\0'))
            .ok_or(AdminError::Invalid)?;
        Ok(Self {
            id: Uuid::try_parse(id).map_err(|_| AdminError::Invalid)?,
            nickname_key: key.into(),
        })
    }
}

/// Deleting an account removes its row from the match, so the missing seats are filled in.
pub fn fill_seats(participants: i32, mut players: Vec<MatchPlayer>) -> Vec<MatchPlayer> {
    for seat in 0..participants {
        if !players.iter().any(|player| player.seat == seat) {
            players.push(MatchPlayer {
                seat,
                kind: PlayerKind::Deleted,
                account_id: None,
                nickname: None,
                outcome: None,
                opened_safe: None,
                rank: None,
                tied: false,
                forfeited: false,
            });
        }
    }
    players.sort_by_key(|player| player.seat);
    players
}

pub const RECENT_RUNS: usize = 20;

/// One entry per job, in a fixed order, so a job that never reported shows up empty instead
/// of disappearing.
pub fn summarize_jobs(mut runs: Vec<JobRunView>) -> Vec<JobStatus> {
    runs.sort_by(|a, b| {
        (b.finished_at, b.started_at, &b.step).cmp(&(a.finished_at, a.started_at, &a.step))
    });
    JobName::ALL
        .into_iter()
        .map(|job| {
            let mine = || runs.iter().filter(move |run| run.job == job);
            let last = |outcome| mine().find(|run| run.outcome == outcome).cloned();
            JobStatus {
                job,
                last_succeeded: last(RunOutcome::Succeeded),
                last_failed: last(RunOutcome::Failed),
                recent: mine().take(RECENT_RUNS).cloned().collect(),
            }
        })
        .collect()
}

/// A live page continues after a room or match ID, given in its canonical form only.
pub fn live_cursor(text: &str) -> Result<Uuid, AdminError> {
    Uuid::parse_str(text)
        .ok()
        .filter(|id| !id.is_nil() && id.to_string() == text)
        .ok_or(AdminError::Invalid)
}

/// Every account a live page names, at most four seats for each of its matches.
pub fn live_accounts(page: &LiveMatches) -> Result<Vec<Uuid>, AdminError> {
    if page.matches.len() > LIVE_PAGE_SIZE {
        return Err(AdminError::LiveUnavailable);
    }
    let mut accounts = Vec::new();
    for found in &page.matches {
        if found.accounts.len() > 4 {
            return Err(AdminError::LiveUnavailable);
        }
        for account in found.accounts.iter().flatten() {
            accounts.push(Uuid::parse_str(account).map_err(|_| AdminError::LiveUnavailable)?);
        }
    }
    accounts.sort_unstable();
    accounts.dedup();
    Ok(accounts)
}

/// Progress must describe exactly these seats on a board of this size, or nothing at all.
fn progress_fits(found: &LiveMatch) -> bool {
    match found.safe_cells {
        Some(0) => false,
        Some(total) => {
            found.seats.is_empty()
                || (found.seats.len() == found.accounts.len()
                    && found.seats.iter().all(|seat| seat.opened_safe <= total))
        }
        None => found.seats.is_empty(),
    }
}

/// Seats with the names the read model still has. What the game server sent is checked, not
/// trusted: anything but IDs, or progress that does not fit the seats, makes the whole page
/// unavailable.
pub fn name_seats(
    page: LiveMatches,
    names: &HashMap<Uuid, String>,
) -> Result<LiveMatchesView, AdminError> {
    let id = |text: &str| Uuid::parse_str(text).map_err(|_| AdminError::LiveUnavailable);
    let matches = page
        .matches
        .into_iter()
        .map(|found| {
            if !progress_fits(&found) {
                return Err(AdminError::LiveUnavailable);
            }
            let participants = found
                .accounts
                .iter()
                .enumerate()
                .map(|(index, account)| {
                    let account_id = account.as_deref().map(id).transpose()?;
                    let seat = found.seats.get(index);
                    Ok(LiveParticipant {
                        nickname: account_id.and_then(|account| names.get(&account).cloned()),
                        account_id,
                        opened_safe: seat.map(|seat| seat.opened_safe),
                        connection: seat.map(|seat| seat.connection),
                    })
                })
                .collect::<Result<_, AdminError>>()?;
            Ok(LiveMatchView {
                match_id: id(&found.match_id)?,
                kind: found.kind,
                elapsed_seconds: found.elapsed_seconds,
                safe_cells: found.safe_cells,
                participants,
            })
        })
        .collect::<Result<_, AdminError>>()?;
    let next = page
        .next
        .map(|next| live_cursor(&next).map(|id| id.to_string()))
        .transpose()
        .map_err(|_| AdminError::LiveUnavailable)?;
    Ok(LiveMatchesView { matches, next })
}
