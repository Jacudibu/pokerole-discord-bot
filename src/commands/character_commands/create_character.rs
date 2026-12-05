use crate::shared::choices::GenderChoice;
use crate::shared::emoji_creation::create_emojis_for_pokemon;
use crate::shared::game_data_lookup::GameDataLookup;
use serenity::all::{CreateMessage, GetMessages};
use serenity::model::user::User;

use crate::commands::autocompletion::autocomplete_pokemon;
use crate::commands::character_commands::validate_user_input;
use crate::commands::{
    Error, ensure_guild_exists, ensure_user_exists, get_guild_default_currency,
    pokemon_from_autocomplete_string, send_ephemeral_reply, send_error,
};
use crate::shared::PoiseContext;
use crate::shared::action_log::{ActionType, LogActionArguments, log_action};
use crate::shared::character::update_character_post_with_poise_context;
use crate::shared::enums::Gender;
use crate::shared::utility::level_calculations;

/// Create a new character within the database.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn create_character(
    ctx: PoiseContext<'_>,
    #[description = "Who owns the character?"] player: User,
    #[description = "What's the character's name?"] name: String,
    #[autocomplete = "autocomplete_pokemon"]
    #[description = "What kind of pokemon are you?"]
    pokemon_species: String,
    #[description = "Optional. Does it glow in the dark? Defaults to false."] is_shiny: Option<
        bool,
    >,
    #[description = "Which phenotype?"] gender: GenderChoice,
    #[description = "Optional. Defaults to 0."]
    #[min = 0_i64]
    exp: Option<i64>,
    #[description = "Optional. Defaults to 500."]
    #[min = 0_i64]
    money: Option<i64>,
) -> Result<(), Error> {
    execute(
        ctx,
        player,
        name,
        pokemon_species,
        is_shiny,
        gender.into(),
        exp,
        money,
    )
    .await
}

/// Deprecated. Use create_character instead.
#[allow(clippy::too_many_arguments)]
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "ADMINISTRATOR"
)]
pub async fn initialize_character(
    ctx: PoiseContext<'_>,
    #[description = "Who owns the character?"] player: User,
    #[description = "What's the character's name?"] name: String,
    #[autocomplete = "autocomplete_pokemon"]
    #[description = "What kind of pokemon are you?"]
    pokemon_species: String,
    #[description = "Optional. Does it glow in the dark? Defaults to false."] is_shiny: Option<
        bool,
    >,
    #[description = "Which phenotype?"] gender: GenderChoice,
    #[description = "Optional. Defaults to 0."]
    #[min = 0_i64]
    exp: Option<i64>,
    #[description = "Optional. Defaults to 500."]
    #[min = 0_i64]
    money: Option<i64>,
) -> Result<(), Error> {
    execute(
        ctx,
        player,
        name,
        pokemon_species,
        is_shiny,
        gender.into(),
        exp,
        money,
    )
    .await
}

async fn execute(
    ctx: PoiseContext<'_>,
    player: User,
    name: String,
    pokemon_species: String,
    is_shiny: Option<bool>,
    gender: Gender,
    exp: Option<i64>,
    money: Option<i64>,
) -> Result<(), Error> {
    if let Err(e) = validate_user_input(name.as_str()) {
        return send_error(&ctx, e).await;
    }

    let user_id = player.id.get() as i64;
    let guild_id = ctx.guild_id().expect("Command is guild_only").get() as i64;

    ensure_guild_exists(&ctx, guild_id).await?;
    ensure_user_exists(&ctx, user_id, guild_id).await;

    let pokemon = pokemon_from_autocomplete_string(&ctx, &pokemon_species).await?;
    let is_shiny = is_shiny.unwrap_or(false);
    let exp = exp.unwrap_or(0);
    let money = money.unwrap_or(500);
    let phenotype = gender as i64;

    let message = ctx
        .channel_id()
        .send_message(
            ctx,
            CreateMessage::new().content(
                "[Placeholder. This should get replaced or deleted within a couple seconds.]",
            ),
        )
        .await?;

    if let Ok(messages) = ctx.channel_id().messages(ctx, GetMessages::new()).await {
        if messages.len() > 10 {
            send_error(&ctx, "Seems like there's already been a looot of messages been sent in this channel! Cannot create a character here, that seems wrong.").await?;
            message.delete(ctx).await?;
            return Ok(());
        }
    }

    let stat_message_id = message.id.get() as i64;
    let stat_channel_id = message.channel_id.get() as i64;
    let creation_date = chrono::Utc::now().date_naive();

    let level = level_calculations::calculate_level_from_experience(exp);
    let mon = level_calculations::get_usual_evolution_stage_for_level(
        level,
        pokemon,
        ctx.data().game.get_by_context(&ctx).await,
        None,
    );

    let record = sqlx::query!(
        "INSERT INTO character (id, user_id, guild_id, name, stat_message_id, stat_channel_id, creation_date, experience, species_api_id, is_shiny, phenotype,\
                                stat_strength, stat_dexterity, stat_vitality, stat_special, stat_insight
) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        Option::<u32>::None, // id is auto-generated
        user_id,
        guild_id,
        name,
        stat_message_id,
        stat_channel_id,
        creation_date,
        exp,
        pokemon.species_id.0,
        is_shiny,
        phenotype,
        mon.strength.min,
        mon.dexterity.min,
        mon.vitality.min,
        mon.special.min,
        mon.insight.min,
    ).fetch_one(&ctx.data().database)
        .await;

    create_emojis_for_pokemon(&ctx, pokemon, &gender, is_shiny).await;

    if let Ok(record) = record {
        let currency_data = get_guild_default_currency(&ctx, guild_id).await?;

        let _ = sqlx::query!(
            "INSERT INTO currency_character (character_id, currency_id, amount) VALUES (?, ?, ?)",
            record.id,
            currency_data.id,
            money
        )
        .execute(&ctx.data().database)
        .await;

        send_ephemeral_reply(&ctx, "Character has been successfully created!").await?;
        update_character_post_with_poise_context(&ctx, record.id).await;
        log_action(
            &ActionType::GuildSetup,
            LogActionArguments::triggered_by_user(&ctx),
            &format!(
                "Initialized character {} ({}) with {} {} and {} exp.",
                name, pokemon.name, money, currency_data.emoji, exp
            ),
        )
        .await;
        ctx.data()
            .cache
            .update_character_names(&ctx.data().database)
            .await;
        return Ok(());
    }

    send_error(&ctx, "Something went wrong! Does a character with this name already exist for this specific player?").await?;
    message.delete(ctx).await?;

    Ok(())
}
