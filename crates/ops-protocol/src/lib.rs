//! Contracts shared by the operator service and the game server's private operations listener.
//! Role requirements and request signatures live here once so both processes agree.
pub mod commands;
pub mod live;
pub mod service;
pub mod signing;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Ordered from the least to the most privileged role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    Moderator,
    Owner,
}
impl Role {
    pub const ALL: [Self; 3] = [Self::Viewer, Self::Moderator, Self::Owner];
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Moderator => "moderator",
            Self::Owner => "owner",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.as_str() == value)
    }
    pub fn allows(self, permission: Permission) -> bool {
        self >= permission.required_role()
    }
    pub fn permissions(self) -> Vec<Permission> {
        Permission::ALL
            .into_iter()
            .filter(|permission| self.allows(*permission))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    ReadOwnAccess,
    ManageOwnSessions,
    ManageOwnPasskeys,
    /// Service state and anonymous totals.
    ReadOperations,
    /// Accounts, finished matches and daily records, in the few fields operators need.
    ReadPlayers,
    ReadOwnAudit,
    ReadAllAudit,
    ReadOperators,
    ManageOperators,
    /// Nickname resets, timed suspensions and ranking exclusions, their lifting, and daily
    /// record invalidation.
    IssueSanctions,
    /// Measures without an end, and lifting them.
    IssuePermanentSanctions,
    /// Publishing and withdrawing notices to players.
    ManageNotices,
    /// Maintenance windows and feature switches.
    ManageService,
    /// Ending a running match with no winner.
    VoidMatches,
}
impl Permission {
    pub const ALL: [Self; 14] = [
        Self::ReadOwnAccess,
        Self::ManageOwnSessions,
        Self::ManageOwnPasskeys,
        Self::ReadOperations,
        Self::ReadPlayers,
        Self::ReadOwnAudit,
        Self::ReadAllAudit,
        Self::ReadOperators,
        Self::ManageOperators,
        Self::IssueSanctions,
        Self::IssuePermanentSanctions,
        Self::ManageNotices,
        Self::ManageService,
        Self::VoidMatches,
    ];
    pub const fn required_role(self) -> Role {
        match self {
            Self::ReadOwnAccess
            | Self::ManageOwnSessions
            | Self::ManageOwnPasskeys
            | Self::ReadOperations
            | Self::ReadPlayers => Role::Viewer,
            Self::ReadOwnAudit | Self::IssueSanctions | Self::ManageNotices => Role::Moderator,
            Self::ReadAllAudit
            | Self::ReadOperators
            | Self::ManageOperators
            | Self::IssuePermanentSanctions
            | Self::ManageService
            | Self::VoidMatches => Role::Owner,
        }
    }
    /// A passkey assertion within the last five minutes, separate from the sign-in itself.
    pub const fn requires_reauth(self) -> bool {
        matches!(
            self,
            Self::ManageOwnPasskeys
                | Self::ManageOperators
                | Self::IssuePermanentSanctions
                | Self::ManageService
                | Self::VoidMatches
        )
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOwnAccess => "read_own_access",
            Self::ManageOwnSessions => "manage_own_sessions",
            Self::ManageOwnPasskeys => "manage_own_passkeys",
            Self::ReadOperations => "read_operations",
            Self::ReadPlayers => "read_players",
            Self::ReadOwnAudit => "read_own_audit",
            Self::ReadAllAudit => "read_all_audit",
            Self::ReadOperators => "read_operators",
            Self::ManageOperators => "manage_operators",
            Self::IssueSanctions => "issue_sanctions",
            Self::IssuePermanentSanctions => "issue_permanent_sanctions",
            Self::ManageNotices => "manage_notices",
            Self::ManageService => "manage_service",
            Self::VoidMatches => "void_matches",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_matrix_matches_the_approved_design() {
        use Permission::*;
        assert_eq!(
            Role::Viewer.permissions(),
            [
                ReadOwnAccess,
                ManageOwnSessions,
                ManageOwnPasskeys,
                ReadOperations,
                ReadPlayers
            ]
        );
        assert_eq!(
            Role::Moderator.permissions(),
            [
                ReadOwnAccess,
                ManageOwnSessions,
                ManageOwnPasskeys,
                ReadOperations,
                ReadPlayers,
                ReadOwnAudit,
                IssueSanctions,
                ManageNotices
            ]
        );
        assert_eq!(Role::Owner.permissions(), Permission::ALL);
        let sensitive: Vec<_> = Permission::ALL
            .into_iter()
            .filter(|permission| permission.requires_reauth())
            .collect();
        assert_eq!(
            sensitive,
            [
                ManageOwnPasskeys,
                ManageOperators,
                IssuePermanentSanctions,
                ManageService,
                VoidMatches
            ]
        );
    }

    #[test]
    fn wire_names_are_stable_and_round_trip() {
        for role in Role::ALL {
            assert_eq!(Role::parse(role.as_str()), Some(role));
            assert_eq!(
                serde_json::to_value(role).unwrap(),
                serde_json::json!(role.as_str())
            );
        }
        for permission in Permission::ALL {
            assert_eq!(
                serde_json::to_value(permission).unwrap(),
                serde_json::json!(permission.as_str())
            );
        }
        assert_eq!(Role::parse("Owner"), None);
        assert_eq!(Role::parse("root"), None);
    }
}
