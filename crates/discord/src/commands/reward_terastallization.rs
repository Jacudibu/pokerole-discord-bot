use super::reward_followup::join_names;
use super::use_terastallization::into_tera_type;
use crate::action_log::{ActionType, LogActionArguments, log_action};
use crate::autocompletion::{autocomplete_character_name, autocomplete_pokemon_type};
use crate::character_post::update_character_post_with_poise_context;
use crate::choices::PokemonTypeChoice;
use crate::lookups::{parse_character_names, parse_variadic_args, send_error};
use crate::pokemon_types::RegularPokemonTypes;
use backend::character::CharacterRef;
use backend::character::terastallization::{self, UnlockTerastallizationError};
use backend::errors::CommandInvocationError;
use pokerole_discord_bot::{Error, PoiseContext};

/// Reward players with a Terastallization charge.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn reward_terastallization(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_pokemon_type"]
    #[description = "Which Type?"]
    tera_type: PokemonTypeChoice,
    #[description = "Whom?"]
    #[autocomplete = "autocomplete_character_name"]
    character1: String,
    #[autocomplete = "autocomplete_character_name"] character2: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character3: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character4: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character5: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character6: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character7: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character8: Option<String>,
    #[autocomplete = "autocomplete_character_name"] character9: Option<String>,
) -> Result<(), Error> {
    let tera_type = RegularPokemonTypes::from(tera_type);
    let names = parse_variadic_args(
        character1, character2, character3, character4, character5, character6, character7,
        character8, character9,
    );
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let characters = match parse_character_names(&ctx, guild_id, &names).await {
        Ok(characters) => characters,
        Err(error) => return send_error(&ctx, &error).await,
    };
    let targets = characters
        .iter()
        .map(|x| CharacterRef {
            id: x.id,
            name: x.name.clone(),
        })
        .collect();

    terastallization::unlock_terastallization(
        &ctx.data().database,
        targets,
        into_tera_type(tera_type),
    )
    .await
    .map_err(into_command_error)?;

    // The charges are unlocked, so a failed reply must not skip the post updates or log entries.
    let defer_result = ctx.defer().await;
    for character in &characters {
        update_character_post_with_poise_context(&ctx, character.id).await;
        log_action(
            &ActionType::TerastallizationUnlock,
            LogActionArguments::triggered_by_user(&ctx),
            render_unlock_log(tera_type, &character.name),
        )
        .await;
    }

    let reply_result = ctx
        .say(render_unlock(
            tera_type,
            characters.iter().map(|x| x.name.as_str()),
        ))
        .await;
    defer_result?;
    reply_result?;
    Ok(())
}

fn render_unlock<'a>(
    tera_type: RegularPokemonTypes,
    names: impl IntoIterator<Item = &'a str>,
) -> String {
    format!(
        "Unlocked a {tera_type} Terastallization Charge for {}!",
        join_names(names)
    )
}

fn render_unlock_log(tera_type: RegularPokemonTypes, character_name: &str) -> String {
    format!("Added 1 {tera_type} to {character_name}")
}

/// Turns the error into what the global error handler shows to the user.
fn into_command_error(error: UnlockTerastallizationError) -> Error {
    match error {
        UnlockTerastallizationError::CharacterNotFound { character_name } => {
            CommandInvocationError::new(format!(
                "Unable to find a character named {character_name}. Nothing has been changed.\n**Internal cache must be out of date. Please let me know if this ever happens.**"
            ))
            .should_be_logged()
            .into()
        }
        UnlockTerastallizationError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_unlock() {
        assert_eq!(
            format!(
                "Unlocked a {} Terastallization Charge for Ash, Misty!",
                RegularPokemonTypes::Fire
            ),
            render_unlock(RegularPokemonTypes::Fire, ["Ash", "Misty"])
        );
    }

    #[test]
    fn renders_unlock_log() {
        assert_eq!(
            format!("Added 1 {} to Ash", RegularPokemonTypes::Fire),
            render_unlock_log(RegularPokemonTypes::Fire, "Ash")
        );
    }
}
