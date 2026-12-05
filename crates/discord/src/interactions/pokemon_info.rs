//! The buttons which show more about a Pokémon.
//!
//! The custom ids (`moves_pikachu`) must stay stable, as old messages keep their buttons.

use crate::commands::learns::learns_reply;
use crate::interactions::disable_button::disable_used_button;
use backend::errors::ParseError;
use pokerole_discord_bot::{
    Data, Error, GameDataLookup, get_any_pokemon_emoji_with_space, split_long_messages,
};
use serenity::all::{
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateInteractionResponseFollowup,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PokemonButton {
    Abilities,
    AllMoves,
    Efficiency,
    Moves,
    Pokedex,
}

impl PokemonButton {
    const ALL: [PokemonButton; 5] = [
        Self::Abilities,
        Self::AllMoves,
        Self::Efficiency,
        Self::Moves,
        Self::Pokedex,
    ];

    fn prefix(self) -> &'static str {
        match self {
            Self::Abilities => "abilities",
            Self::AllMoves => "learns-all",
            Self::Efficiency => "efficiency",
            Self::Moves => "moves",
            Self::Pokedex => "pokedex",
        }
    }
}

pub fn custom_id(button: PokemonButton, pokemon_name: &str) -> String {
    format!("{}_{pokemon_name}", button.prefix())
}

fn parse_custom_id(custom_id: &str) -> Option<(PokemonButton, &str)> {
    let (prefix, name) = custom_id.split_once('_')?;
    let button = PokemonButton::ALL
        .into_iter()
        .find(|button| button.prefix() == prefix)?;
    Some((button, name))
}

pub fn is_pokemon_info(interaction: &ComponentInteraction) -> bool {
    matches!(interaction.data.kind, ComponentInteractionDataKind::Button)
        && parse_custom_id(&interaction.data.custom_id).is_some()
}

pub async fn handle(
    ctx: &Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let Some((button, name)) = parse_custom_id(&interaction.data.custom_id) else {
        return Ok(());
    };
    disable_used_button(ctx, interaction).await?;

    let game_data = data
        .game
        .get_by_interaction(&interaction, &data.database)
        .await;
    let pokemon = game_data
        .pokemon
        .get(name)
        .ok_or_else(|| ParseError::new(format!("Unknown Pokémon in button: {name}")))?;
    let emoji = || get_any_pokemon_emoji_with_space(ctx, &data.database, pokemon);

    let replies = match button {
        PokemonButton::Moves => {
            let followup = learns_reply(pokemon, emoji().await)
                .to_slash_followup_response(CreateInteractionResponseFollowup::new());
            interaction.create_followup(ctx, followup).await?;
            return Ok(());
        }
        PokemonButton::AllMoves => {
            split_long_messages(pokemon.build_all_learnable_moves_list(emoji().await).into())
        }
        PokemonButton::Pokedex => split_long_messages(pokemon.build_pokedex_string()),
        PokemonButton::Efficiency => vec![
            data.game
                .type_efficiency
                .get_type_resistances_string(pokemon, emoji().await),
        ],
        PokemonButton::Abilities => vec![
            pokemon
                .abilities
                .build_ability_string(&emoji().await, &pokemon.name, &game_data.abilities)
                .into(),
        ],
    };

    for reply in replies {
        interaction.message.reply(ctx, reply).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_id_formats_are_stable() {
        for (id, button) in [
            ("abilities_mr. mime", PokemonButton::Abilities),
            ("learns-all_mr. mime", PokemonButton::AllMoves),
            ("efficiency_mr. mime", PokemonButton::Efficiency),
            ("moves_mr. mime", PokemonButton::Moves),
            ("pokedex_mr. mime", PokemonButton::Pokedex),
        ] {
            assert_eq!(id, custom_id(button, "mr. mime"));
            assert_eq!(Some((button, "mr. mime")), parse_custom_id(id));
        }
    }

    #[test]
    fn other_buttons_are_not_claimed() {
        assert_eq!(None, parse_custom_id("metronome"));
        assert_eq!(None, parse_custom_id("toggle-role_1"));
    }
}
