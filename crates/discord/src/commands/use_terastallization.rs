use crate::autocompletion::{autocomplete_owned_character_name, autocomplete_pokemon_type};
use crate::character_post::update_character_post_with_poise_context;
use crate::choices::PokemonTypeChoice;
use crate::lookups::find_character;
use crate::pokemon_types::RegularPokemonTypes;
use backend::character::terastallization::{
    self, TeraType, UseTerastallizationError, UseTerastallizationRequest,
};
use backend::errors::{CommandInvocationError, ValidationError};
use pokerole_discord_bot::{Error, PoiseContext};

/// Use a Terastallization charge.
#[poise::command(slash_command, guild_only)]
pub async fn use_terastallization(
    ctx: PoiseContext<'_>,
    #[autocomplete = "autocomplete_pokemon_type"]
    #[description = "Which Type?"]
    tera_type: PokemonTypeChoice,
    #[description = "Which Character?"]
    #[autocomplete = "autocomplete_owned_character_name"]
    character: String,
) -> Result<(), Error> {
    let tera_type = RegularPokemonTypes::from(tera_type);
    let guild_id = ctx.guild_id().expect("Command is guild_only").get();
    let character = find_character(ctx.data(), guild_id, &character).await?;

    let user_id = ctx.author().id.get() as i64;
    let request = UseTerastallizationRequest {
        character_id: character.id,
        character_user_id: character.user_id as i64,
        character_name: character.name,
        tera_type: into_tera_type(tera_type),
    };
    let used = terastallization::use_terastallization(&ctx.data().database, user_id, request)
        .await
        .map_err(|e| into_command_error(e, tera_type))?;

    // The charge is used up, so a failed reply must not skip the post update.
    let reply_result = ctx
        .say(render_used_terastallization(
            &used.character_name,
            tera_type,
        ))
        .await
        .map(|_| ());
    update_character_post_with_poise_context(&ctx, character.id).await;
    reply_result?;
    Ok(())
}

pub(super) fn into_tera_type(tera_type: RegularPokemonTypes) -> TeraType {
    match tera_type {
        RegularPokemonTypes::Normal => TeraType::Normal,
        RegularPokemonTypes::Fighting => TeraType::Fighting,
        RegularPokemonTypes::Flying => TeraType::Flying,
        RegularPokemonTypes::Poison => TeraType::Poison,
        RegularPokemonTypes::Ground => TeraType::Ground,
        RegularPokemonTypes::Rock => TeraType::Rock,
        RegularPokemonTypes::Bug => TeraType::Bug,
        RegularPokemonTypes::Ghost => TeraType::Ghost,
        RegularPokemonTypes::Steel => TeraType::Steel,
        RegularPokemonTypes::Fire => TeraType::Fire,
        RegularPokemonTypes::Water => TeraType::Water,
        RegularPokemonTypes::Grass => TeraType::Grass,
        RegularPokemonTypes::Electric => TeraType::Electric,
        RegularPokemonTypes::Psychic => TeraType::Psychic,
        RegularPokemonTypes::Ice => TeraType::Ice,
        RegularPokemonTypes::Dragon => TeraType::Dragon,
        RegularPokemonTypes::Dark => TeraType::Dark,
        RegularPokemonTypes::Fairy => TeraType::Fairy,
    }
}

fn render_used_terastallization(character_name: &str, tera_type: RegularPokemonTypes) -> String {
    format!("{character_name} used a {tera_type} Terastallization!")
}

/// Turns the error into what the global error handler shows to the user.
/// [ValidationError]s are not logged by it, unexpected database errors are.
fn into_command_error(error: UseTerastallizationError, tera_type: RegularPokemonTypes) -> Error {
    match error {
        UseTerastallizationError::NotYourCharacter { character_name } => ValidationError::new(
            format!("You don't seem to own a character named {character_name} on this server."),
        )
        .into(),
        UseTerastallizationError::NoChargesLeft { character_name, .. } => {
            ValidationError::new(format!(
                "{character_name} doesn't seem to have any {tera_type} Terastallization charges left!"
            ))
            .into()
        }
        UseTerastallizationError::CharacterNotFound { character_name } => {
            CommandInvocationError::new(format!(
                "Unable to find a character named {character_name}.\n**Internal cache must be out of date. Please let me know if this ever happens.**"
            ))
            .should_be_logged()
            .into()
        }
        UseTerastallizationError::Database(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_used_terastallization() {
        assert_eq!(
            format!("Ash used a {} Terastallization!", RegularPokemonTypes::Fire),
            render_used_terastallization("Ash", RegularPokemonTypes::Fire)
        );
    }

    #[test]
    fn renders_no_charges_left() {
        let error = into_command_error(
            UseTerastallizationError::NoChargesLeft {
                character_name: "Ash".into(),
                tera_type: TeraType::Fire,
            },
            RegularPokemonTypes::Fire,
        );

        assert_eq!(
            format!(
                "Ash doesn't seem to have any {} Terastallization charges left!",
                RegularPokemonTypes::Fire
            ),
            error.to_string()
        );
    }
}
