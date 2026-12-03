/// Applies wherever a command validates a wallet name.
const MAX_WALLET_NAME_LENGTH: usize = 30;

pub mod about;
pub mod add_wallet_owner;
pub mod area_attack_roll;
pub mod attack_roll;
pub mod create_wallet;
pub mod edit_wallet;
pub mod give_currency;
pub mod pay;
pub mod reward_currency;
pub mod reward_experience;
mod reward_followup;
pub mod reward_giving_combat_tutorial;
pub mod reward_giving_tour;
pub mod reward_money;
mod reward_new_player_help;
pub mod reward_spar;
pub mod reward_terastallization;
pub mod roll;
mod roll_rendering;
pub mod store_gm_experience;
pub mod successive_action_roll;
pub mod use_gm_experience;
pub mod use_terastallization;
pub mod wallet_info;
mod wallet_post;
pub mod withdraw;
