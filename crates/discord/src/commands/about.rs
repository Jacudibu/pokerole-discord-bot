use pokerole_discord_bot::{Error, PoiseContext};

/// Blah blah blah
#[poise::command(slash_command)]
pub async fn about(ctx: PoiseContext<'_>) -> Result<(), Error> {
    ctx.say(about_text()).await?;
    Ok(())
}

fn about_text() -> String {
    // GIT_HASH is set by build.rs
    format!(
        "\
```k4rpOS v{}```
Made with love, cookies and <:ferris_happy:1120237205013663804>!
**You may use this bot on other discord servers as you see fit. Character data is server specific, so there's no need to worry about breaking anything!**
For help and support, check out the bot development & support discord server: <https://discord.gg/jVrv2YG2zU>
Custom commands and house data for your server are also totally possible, there are already multiple servers using those.
## Support bot development on Ko-Fi!
If you enjoy using the bot and want to support me, you can send some money over on [Ko-Fi](<https://ko-fi.com/jacudibu>)!

*Donations are completely optional. There are no features hidden behind a paywall.*
*Development, hosting and support for custom data or custom commands will continue independent of donations.*
*It also won't entitle you to priority support or feature requests: I'll work on whatever feels fun for me, whenever I want.*
## Semi-Useful Links
- Custom Bot Data: [GitHub Repository](<https://github.com/Jacudibu/pokerole-custom-data>)
- Source Code (outdated, I moved to a self-hosted git thanks to AI theft): [GitHub Repository](<https://github.com/Jacudibu/pokerole-discord-bot>)
### External Data Sources
- **Original Pokerole System**: <https://www.pokeroleproject.com>
- Pokerole specific data is taken from **Pokerole-Data** [[Link](<https://github.com/Pokerole-Software-Development/Pokerole-Data>)]
- Raw pokemon data taken from **pokeAPI** [[Link](<https://github.com/PokeAPI/pokeapi>) – [License](<https://github.com/PokeAPI/pokeapi/blob/master/LICENSE.md>)]
Thanks to all of these projects for the effort they put in! <3
",
        version(env!("GIT_HASH"))
    )
}

fn version(git_hash: &str) -> String {
    if git_hash.is_empty() {
        "develop".to_string()
    } else {
        format!("0x{git_hash}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_text_fits_into_a_discord_message() {
        assert!(about_text().chars().count() <= 2000);
    }

    #[test]
    fn version_without_git_hash_is_unknown() {
        assert_eq!("develop", version(""));
        assert_eq!("0x1234ab", version("1234ab"));
    }
}
