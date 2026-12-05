use crate::emoji::get_any_pokemon_emoji_with_space;
use crate::game_data_lookup::GameDataLookup;
use crate::lookups::ensure_guild_exists;
use crate::message_splitting::split_long_messages;
use crate::{Error, PoiseContext};
use backend::guild::{self, SpeciesCount};
use game_data::GameData;
use game_data::parser::custom_data::PokemonSpeciesId;
use log::warn;
use sqlx::{Pool, Sqlite};

/// View some fancy server stats.
#[poise::command(slash_command, guild_only)]
pub async fn server_stats(ctx: PoiseContext<'_>) -> Result<(), Error> {
    let defer = ctx.defer();
    let guild_id = ctx.guild_id().expect("Command is guild_only!").get() as i64;

    ensure_guild_exists(&ctx, guild_id).await?;

    let stats = guild::load_server_stats(&ctx.data().database, guild_id).await?;
    let species_lines = build_species_lines(
        ctx.serenity_context(),
        &ctx.data().database,
        ctx.data().game.get_by_context(&ctx).await,
        &stats.played_species,
    )
    .await;
    let result = render_server_stats(
        stats.completed_quest_count,
        stats.played_species.is_empty(),
        &species_lines,
    );

    let _ = defer.await;

    for message in split_long_messages(result) {
        let result = ctx.reply(message).await;
        if let Err(error) = result {
            let _ = ctx
                .reply(&format!(
                    "Encountered an unexpected error:\n```{}```",
                    error
                ))
                .await;
        }
    }

    Ok(())
}

/// Species which can't be resolved are logged and left out.
async fn build_species_lines(
    context: &serenity::all::Context,
    database: &Pool<Sqlite>,
    game_data: &GameData,
    played_species: &[SpeciesCount],
) -> String {
    let mut lines = String::new();
    for species in played_species {
        let species_id = PokemonSpeciesId(species.species_id as u16);
        if let Some(pokemon) = game_data.pokemon_by_database_id.get(&species_id) {
            let emoji = get_any_pokemon_emoji_with_space(context, database, pokemon).await;
            lines.push_str(&render_species(&emoji, &pokemon.name, species.count));
        } else {
            warn!("Was unable to resolve species api id {}", species_id.0);
        }
    }

    lines
}

fn render_species(emoji: &str, name: &str, count: i64) -> String {
    format!("- {emoji}{name}: {count}\n")
}

fn render_server_stats(
    completed_quest_count: i64,
    has_no_characters: bool,
    species_lines: &str,
) -> String {
    // TODO: Show the total wealth of characters and shops.
    let species = if has_no_characters {
        "None! Oh no."
    } else {
        species_lines
    };

    format!(
        "# Server Stats\n- Completed Quests: {completed_quest_count}\n### Played Species Overview\n{species}\n*(Got any other ideas for what should be displayed here? Lemme know and I might add it!)*"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOOTER: &str = "\n*(Got any other ideas for what should be displayed here? Lemme know and I might add it!)*";

    #[test]
    fn renders_played_species() {
        let lines = render_species("", "Pikachu", 2);

        assert_eq!(
            format!(
                "# Server Stats\n- Completed Quests: 3\n### Played Species Overview\n- Pikachu: 2\n{FOOTER}"
            ),
            render_server_stats(3, false, &lines)
        );
    }

    #[test]
    fn renders_server_without_characters() {
        assert_eq!(
            format!(
                "# Server Stats\n- Completed Quests: 0\n### Played Species Overview\nNone! Oh no.{FOOTER}"
            ),
            render_server_stats(0, true, "")
        );
    }
}
