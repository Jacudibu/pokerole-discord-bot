//! Checks the custom data for mistakes. Meant for the CI of the data repository.
//!
//! Uses the same environment variables as the bot to find the data.
//! Exits with 1 if there are any issues.

use game_data::parser::multi_source_parser::DataPaths;
use game_data::validation::validate;
use std::process::ExitCode;

fn main() -> ExitCode {
    // Problems within Pokerole-Data and PokeAPI are only logged, they can't be fixed in our data.
    env_logger::init();

    let paths = match data_paths_from_env() {
        Ok(paths) => paths,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };

    let reports = validate(&paths);
    if reports.is_empty() {
        println!("Yay, all data looks good!");
        return ExitCode::SUCCESS;
    }

    let mut total = 0;
    for report in reports {
        total += report.issues.len();
        println!("## {} ({})", report.dataset, report.issues.len());
        for issue in report.issues {
            println!("- {issue}");
        }
        println!();
    }
    println!("Found {total} issue(s).");

    ExitCode::FAILURE
}

fn data_paths_from_env() -> Result<DataPaths, String> {
    let var = |name: &str| std::env::var(name).map_err(|_| format!("missing {name}"));
    Ok(DataPaths {
        pokemon_api: var("POKEMON_API")?,
        pokerole_data: var("POKEROLE_DATA")?.into(),
        custom_data: var("CUSTOM_DATA")?.into(),
    })
}
