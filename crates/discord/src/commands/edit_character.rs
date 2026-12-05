//! `/edit_character`

use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{
    autocomplete_character_name, autocomplete_pokemon, autocomplete_pokemon_type,
};
use crate::character_post::update_character_post_with_poise_context;
use crate::choices::PokemonTypeChoice;
use crate::commands::use_terastallization::into_tera_type;
use crate::emoji_creation::create_emojis_for_pokemon;
use crate::game_data_lookup::GameDataLookup;
use crate::lookups::{ensure_user_exists, find_character, pokemon_from_autocomplete_string};
use crate::pokemon_types::RegularPokemonTypes;
use backend::character::editing::{
    Change, EditError, EditRequest, SpeciesChoice, apply_edit, plan_edit,
};
use backend::errors::CommandInvocationError;
use game_data::parser::custom_data::PokemonSpeciesId;
use poise::CreateReply;
use pokerole_discord_bot::{Error, PoiseContext};
use serenity::all::User;

/// Update character data. All arguments are optional.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn edit_character(
    ctx: PoiseContext<'_>,
    #[description = "Which character?"]
    #[autocomplete = "autocomplete_character_name"]
    character: String,
    #[description = "Change their name?"] name: Option<String>,
    #[description = "Change their species?"]
    #[autocomplete = "autocomplete_pokemon"]
    species: Option<String>,
    #[description = "Change from which pokemon their stats should be taken? Useful for unevolved mons at high levels."]
    #[autocomplete = "autocomplete_pokemon"]
    species_override_for_stats: Option<String>,
    #[description = "Change the characters' shiny state."] is_shiny: Option<bool>,
    #[description = "Change Tera Charges for specific Type. Also set tera_count."]
    #[autocomplete = "autocomplete_pokemon_type"]
    tera_type: Option<PokemonTypeChoice>,
    #[description = "Change Tera Charges for specific Type. Also set tera_type."]
    #[min = 0_i64]
    tera_count: Option<i64>,
    #[description = "Transfer ownership to another player."] new_owner: Option<User>,
) -> Result<(), Error> {
    let tera_type = tera_type.map(RegularPokemonTypes::from);
    let tera_charges = match (tera_type, tera_count) {
        (Some(tera_type), Some(count)) => Some((into_tera_type(tera_type), count)),
        (Some(_), None) => {
            return Err(CommandInvocationError::new(
                "To set tera_type, also set tera_count to the amount of tera charges that type should have.",
            )
            .into());
        }
        (None, Some(_)) => {
            return Err(CommandInvocationError::new(
                "To set tera_count, also set tera_type so I know which type you want to change.",
            )
            .into());
        }
        (None, None) => None,
    };

    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;

    let species = match species {
        Some(name) => Some(pokemon_from_autocomplete_string(&ctx, &name).await?),
        None => None,
    };
    let stat_override = match species_override_for_stats {
        Some(name) => Some(pokemon_from_autocomplete_string(&ctx, &name).await?),
        None => None,
    };
    let choice = |pokemon: &game_data::pokemon::Pokemon| SpeciesChoice {
        id: i64::from(pokemon.species_id.0),
        name: pokemon.name.clone(),
    };
    let new_owner_id = new_owner.map(|user| user.id.get() as i64);
    let request = EditRequest {
        name,
        species: species.map(choice),
        stat_override: stat_override.map(choice),
        is_shiny,
        tera_charges,
        new_owner_id,
    };

    let database = &ctx.data().database;
    let plan = plan_edit(database, character.id, request)
        .await
        .map_err(|e| render_error(&e))?;
    if let Some(user_id) = new_owner_id {
        ensure_user_exists(&ctx, user_id, guild_id as i64).await;
    }

    let game_data = ctx.data().game.get_by_context(&ctx).await;
    if plan.needs_emojis {
        let pokemon = match species {
            Some(species) => species,
            None => game_data
                .pokemon_by_database_id
                .get(&PokemonSpeciesId(plan.species_id as u16))
                .expect("Species IDs in database should always be valid!"),
        };
        create_emojis_for_pokemon(&ctx, pokemon, &plan.gender, plan.is_shiny).await;
    }

    apply_edit(database, game_data, character.id, &plan)
        .await
        .map_err(|e| render_error(&e))?;

    if plan.changes_owner {
        ctx.data().cache.update_character_names(database).await;
    }
    update_character_post_with_poise_context(&ctx, character.id).await;

    let changes = render_changes(&plan.changes, tera_type, plan.resets_stats);
    log_action(
        &ActionType::CharacterEdit,
        LogActionArguments::triggered_by_user(&ctx),
        format!("Set {}'s {changes}.", character.name),
    )
    .await;
    let _ = ctx
        .send(
            CreateReply::default()
                .content(format!("Updated {}'s {changes}.", character.name))
                .ephemeral(true),
        )
        .await;
    Ok(())
}

/// `tera_type` is the type of a [Change::TeraCharges], which is shown with its emoji.
fn render_changes(
    changes: &[Change],
    tera_type: Option<RegularPokemonTypes>,
    resets_stats: bool,
) -> String {
    let mut parts: Vec<String> = changes
        .iter()
        .map(|change| match change {
            Change::Species(name) => format!("species to {name}"),
            Change::StatOverride(name) => format!("species stat override to {name}"),
            Change::StatOverrideRemoved => "removed species stat override".to_string(),
            Change::Name(name) => format!("name to {name}"),
            Change::Shiny(is_shiny) => format!("is_shiny to {is_shiny}"),
            Change::TeraCharges(_, count) => {
                let tera_type = tera_type.map(|x| x.to_string()).unwrap_or_default();
                format!("{tera_type} Terastallization count to {count}")
            }
            Change::Owner(user_id) => format!("owner to <@{user_id}>"),
        })
        .collect();
    if resets_stats {
        parts.push("and reset their stats".to_string());
    }
    parts.join(", ")
}

fn render_error(error: &EditError) -> CommandInvocationError {
    match error {
        EditError::SpeciesAndOverride => CommandInvocationError::new(
            "\
You can't (and probably also don't really want to) edit a character's species and its override at the same time:
- Changing the species will remove any existing overrides.
- Overrides are meant for situations where you aren't able to change the species due to to other external constraints.",
        ),
        EditError::NoChanges => CommandInvocationError::new("No changes requested, aborting."),
        EditError::StatReset(e) => CommandInvocationError::new(format!(
            "The changes have been saved, but resetting the stats failed: {e}"
        ))
        .should_be_logged(),
        EditError::Database(e) => CommandInvocationError::new(format!(
            "Something went wrong when editing the character: {e}"
        ))
        .should_be_logged(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_listed_with_the_reset_last() {
        let changes = [Change::Species("Raichu".to_string()), Change::Owner(7)];

        assert_eq!(
            "species to Raichu, owner to <@7>, and reset their stats",
            render_changes(&changes, None, true)
        );
    }
}
