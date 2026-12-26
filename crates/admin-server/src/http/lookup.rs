use super::{Failure, Shared, browser::Caller};
use crate::{
    application::RequestKind,
    domain::{AdminError, ReportFilter},
};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use liar_admin_protocol::{
    AccountDetail, ActionReason, DailyDay, DailyRecord, DashboardView, JobsView, LiveMatchesView,
    LiveRooms, MatchDetail, ReportQueue, ReportSummary, SearchResults, ServiceView,
};
use liar_ops_protocol::Permission;
use serde::Deserialize;
use uuid::Uuid;

pub(super) async fn dashboard(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<DashboardView>, Failure> {
    let (_, at) = app
        .admit(&caller, Permission::ReadOperations, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.dashboard(at.now, app.live.status()).await?))
}

pub(super) async fn service(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<ServiceView>, Failure> {
    let (_, at) = app
        .admit(&caller, Permission::ReadOperations, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.service(at.now, app.live.status()).await?))
}

pub(super) async fn jobs(State(app): Shared, caller: Caller) -> Result<Json<JobsView>, Failure> {
    let (_, at) = app
        .admit(&caller, Permission::ReadOperations, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.jobs(at.now).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Search {
    q: String,
    after: Option<String>,
}

pub(super) async fn search(
    State(app): Shared,
    caller: Caller,
    search: Result<Query<Search>, QueryRejection>,
) -> Result<Json<SearchResults>, Failure> {
    app.admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    let Query(search) = search.map_err(|_| AdminError::Invalid)?;
    Ok(Json(
        app.lookup
            .search(&search.q, search.after.as_deref())
            .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reports {
    #[serde(default)]
    status: ReportFilter,
    reason: Option<ActionReason>,
    after: Option<String>,
}

/// The queue holds player data, so it closes during a recovery like the player pages.
pub(super) async fn reports(
    State(app): Shared,
    caller: Caller,
    query: Result<Query<Reports>, QueryRejection>,
) -> Result<Json<ReportQueue>, Failure> {
    let (_, at) = app
        .admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    let Query(query) = query.map_err(|_| AdminError::Invalid)?;
    Ok(Json(
        app.lookup
            .reports(query.status, query.reason, query.after.as_deref(), at.now)
            .await?,
    ))
}

/// For the menu badge, which reads it in the background: a count, not a listing, so unaudited.
pub(super) async fn report_summary(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<ReportSummary>, Failure> {
    app.admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.report_summary().await?))
}

pub(super) async fn account(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<AccountDetail>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.account(&session, id, at).await?))
}

pub(super) async fn match_detail(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<Uuid>,
) -> Result<Json<MatchDetail>, Failure> {
    let (session, at) = app
        .admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.match_detail(&session, id, at).await?))
}

pub(super) async fn dailies(
    State(app): Shared,
    caller: Caller,
) -> Result<Json<Vec<DailyDay>>, Failure> {
    app.admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    Ok(Json(app.lookup.dailies().await?))
}

pub(super) async fn daily_records(
    State(app): Shared,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<Json<Vec<DailyRecord>>, Failure> {
    app.admit(&caller, Permission::ReadPlayers, RequestKind::Query)
        .await?;
    // Longer than any published identifier.
    if id.len() > 128 || id.contains('\0') {
        return Err(AdminError::Invalid.into());
    }
    Ok(Json(app.lookup.daily_records(id).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LivePage {
    cursor: Option<String>,
}

/// Room lists name hosts, so they need the same permission as the counts but close in a recovery.
pub(super) async fn live_rooms(
    State(app): Shared,
    caller: Caller,
    page: Result<Query<LivePage>, QueryRejection>,
) -> Result<Json<LiveRooms>, Failure> {
    app.admit(&caller, Permission::ReadOperations, RequestKind::Query)
        .await?;
    let Query(page) = page.map_err(|_| AdminError::Invalid)?;
    Ok(Json(app.live.rooms(page.cursor.as_deref()).await?))
}

pub(super) async fn live_matches(
    State(app): Shared,
    caller: Caller,
    page: Result<Query<LivePage>, QueryRejection>,
) -> Result<Json<LiveMatchesView>, Failure> {
    app.admit(&caller, Permission::ReadOperations, RequestKind::Query)
        .await?;
    let Query(page) = page.map_err(|_| AdminError::Invalid)?;
    Ok(Json(app.live.matches(page.cursor.as_deref()).await?))
}
