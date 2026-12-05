//! Which roles may be handed out by the bot.

use serenity::all::{Permissions, Role};

const DANGEROUS_PERMISSIONS: [Permissions; 21] = [
    Permissions::KICK_MEMBERS,
    Permissions::BAN_MEMBERS,
    Permissions::ADMINISTRATOR,
    Permissions::MANAGE_CHANNELS,
    Permissions::VIEW_AUDIT_LOG,
    Permissions::MANAGE_MESSAGES,
    Permissions::MUTE_MEMBERS,
    Permissions::DEAFEN_MEMBERS,
    Permissions::MOVE_MEMBERS,
    Permissions::MANAGE_NICKNAMES,
    Permissions::MANAGE_ROLES,
    Permissions::MANAGE_WEBHOOKS,
    Permissions::MANAGE_GUILD_EXPRESSIONS,
    Permissions::MANAGE_EVENTS,
    Permissions::MANAGE_THREADS,
    Permissions::MODERATE_MEMBERS,
    Permissions::VIEW_CREATOR_MONETIZATION_ANALYTICS,
    Permissions::CREATE_GUILD_EXPRESSIONS,
    Permissions::CREATE_EVENTS,
    Permissions::MANAGE_GUILD,
    Permissions::MENTION_EVERYONE,
];

pub fn does_role_have_dangerous_permissions(role: &Role) -> bool {
    has_dangerous_permissions(role.permissions)
}

fn has_dangerous_permissions(permissions: Permissions) -> bool {
    DANGEROUS_PERMISSIONS
        .iter()
        .any(|dangerous| permissions.contains(*dangerous))
}

#[cfg(test)]
mod tests {
    use super::has_dangerous_permissions;
    use serenity::all::Permissions;

    #[test]
    fn server_management_and_mass_mentions_are_dangerous() {
        assert!(has_dangerous_permissions(Permissions::MANAGE_GUILD));
        assert!(has_dangerous_permissions(Permissions::MENTION_EVERYONE));
        assert!(has_dangerous_permissions(
            Permissions::SEND_MESSAGES | Permissions::MANAGE_GUILD
        ));
    }

    #[test]
    fn ordinary_permissions_are_not_dangerous() {
        assert!(!has_dangerous_permissions(Permissions::empty()));
        assert!(!has_dangerous_permissions(
            Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES
        ));
    }
}
