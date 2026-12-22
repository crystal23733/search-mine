use super::{Failure, Shared, browser::Caller};
use crate::{application::RequestKind, domain::AdminError};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use liar_admin_protocol::{
    AccountDetail, DailyDay, DailyRecord, DashboardView, JobsView, MatchDetail, SearchResults,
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
    Ok(Json(app.lookup.dashboard(at.now).await?))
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
