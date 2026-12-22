//! Finds mistakes in the custom data which the parser tolerates, such as misspelled fields.
//!
//! This is separate from parsing on purpose: The bot should still load whatever is usable, while
//! the CI of the data repository should reject it.

use crate::parser::custom_data::PokemonSpeciesId;
use crate::parser::custom_data::custom_ability::CustomAbility;
use crate::parser::custom_data::custom_item::CustomItem;
use crate::parser::custom_data::custom_move::CustomMove;
use crate::parser::custom_data::custom_pokemon::CustomPokemon;
use crate::parser::custom_data::custom_potion::CustomPotion;
use crate::parser::custom_data::custom_status_effect::CustomStatusEffect;
use crate::parser::custom_data::custom_weather::CustomWeather;
use crate::parser::custom_data::raw_coc_boon::RawCocBoon;
use crate::parser::custom_dataset_parser::CustomDataSet;
use crate::parser::file_reader::{REJECTED_DATA_FILE_NAMES, parse_file};
use crate::parser::multi_source_parser::{DataPaths, parse_data};
use crate::{BASE_DATA_ID, GameData};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const BASE_DATA_FOLDER: &str = "base_data";
const SERVER_DATA_FOLDER: &str = "custom_server_data";
const MAPPING_FILE: &str = "data_mapping.json";

/// All issues of a single dataset.
pub struct Report {
    pub dataset: String,
    pub issues: Vec<String>,
}

/// Returns a report for every dataset which has issues.
pub fn validate(paths: &DataPaths) -> Vec<Report> {
    let server_data_path = paths.custom_data.join(SERVER_DATA_FOLDER);

    let mapping_path = server_data_path.join(MAPPING_FILE);
    let datasets = match parse_file::<Vec<CustomDataSet>>(mapping_path) {
        Ok(datasets) => datasets,
        // Nothing can be parsed without it.
        Err(e) => {
            return vec![Report {
                dataset: MAPPING_FILE.into(),
                issues: vec![format!("Failed to parse file: {e}")],
            }];
        }
    };

    let mut reports = vec![Report {
        dataset: MAPPING_FILE.into(),
        issues: check_mapping(&server_data_path, &datasets),
    }];

    let data = parse_data(paths);
    reports.push(check_dataset(
        &paths.custom_data.join(BASE_DATA_FOLDER),
        &data.base_data,
    ));
    for dataset in &datasets {
        // Can only be missing or belong to another dataset if the server ID is a duplicate.
        if let Some(game_data) = data.custom_data.get(&dataset.server_id)
            && game_data.name == dataset.name
        {
            reports.push(check_dataset(
                &server_data_path.join(&dataset.path),
                game_data,
            ));
        }
    }

    reports.retain(|x| !x.issues.is_empty());
    reports
}

fn check_mapping(server_data_path: &Path, datasets: &[CustomDataSet]) -> Vec<String> {
    let mut issues = Vec::new();

    let mut server_ids = HashSet::from([BASE_DATA_ID]);
    for dataset in datasets {
        if !server_ids.insert(dataset.server_id) {
            issues.push(format!(
                "Server ID {} of {} is already in use",
                dataset.server_id, dataset.name
            ));
        }
        if !server_data_path.join(&dataset.path).is_dir() {
            issues.push(format!(
                "The folder `{}` of {} does not exist",
                dataset.path, dataset.name
            ));
        }
    }

    for entry in list_directory(server_data_path) {
        if entry.is_dir && datasets.iter().all(|x| x.path != entry.name) {
            issues.push(format!(
                "The folder `{}` is not listed in here, so it is never loaded",
                entry.name
            ));
        }
    }

    issues
}

fn check_dataset(path: &Path, data: &GameData) -> Report {
    let mut issues = Vec::new();
    if let Some(parsing_issues) = &data.issues {
        issues.extend_from_slice(parsing_issues.issues());
    }

    for entry in list_directory(path) {
        let folder = entry.name.as_str();
        if !entry.is_dir {
            issues.push(format!(
                "`{folder}` is not inside of a data folder, so it is never loaded"
            ));
            continue;
        }

        match folder {
            "Abilities" => check_folder::<CustomAbility>(path, folder, |x| &x.name, &mut issues),
            "Boons" => check_folder::<RawCocBoon>(path, folder, |x| &x.name, &mut issues),
            "Items" => check_folder::<CustomItem>(path, folder, |x| &x.name, &mut issues),
            "Moves" => check_folder::<CustomMove>(path, folder, |x| &x.name, &mut issues),
            "Potions" => check_folder::<CustomPotion>(path, folder, |x| &x.name, &mut issues),
            "StatusEffects" => {
                check_folder::<CustomStatusEffect>(path, folder, |x| &x.name, &mut issues)
            }
            "Weather" => check_folder::<CustomWeather>(path, folder, |x| &x.name, &mut issues),
            "Pokedex" => {
                let pokemon = read_folder::<CustomPokemon>(path, folder, &mut issues);
                check_duplicate_names(&pokemon, |x| &x.name, &mut issues);
                check_species_ids(&pokemon, data, &mut issues);
                for (file, x) in &pokemon {
                    check_references(file, x, data, &mut issues);
                }
            }
            _ => issues.push(format!(
                "`{folder}` is not a known data folder, so it is never loaded"
            )),
        }
    }

    Report {
        dataset: data.name.clone(),
        issues,
    }
}

fn check_folder<T: DeserializeOwned>(
    path: &Path,
    folder: &str,
    name: fn(&T) -> &str,
    issues: &mut Vec<String>,
) {
    let entries = read_folder::<T>(path, folder, issues);
    check_duplicate_names(&entries, name, issues);
}

/// Returns all entries with the file they are from, and reports files and fields which the parser ignores.
fn read_folder<T: DeserializeOwned>(
    path: &Path,
    folder: &str,
    issues: &mut Vec<String>,
) -> Vec<(String, T)> {
    let mut result = Vec::new();

    let folder_path = path.join(folder);
    for entry in list_directory(&folder_path) {
        let file = format!("{folder}/{}", entry.name);
        if entry.is_dir || !entry.name.ends_with(".json") {
            issues.push(format!(
                "`{file}` is not a .json file, so it is never loaded"
            ));
            continue;
        }
        if REJECTED_DATA_FILE_NAMES.contains(&entry.name.as_str()) {
            issues.push(format!("`{file}` has a file name which the bot skips"));
            continue;
        }

        let Ok(json) = std::fs::read_to_string(folder_path.join(&entry.name)) else {
            continue; // Already reported by the parser
        };
        let mut unknown_fields = Vec::new();
        let parsed =
            serde_ignored::deserialize(&mut serde_json::Deserializer::from_str(&json), |field| {
                unknown_fields.push(field.to_string())
            });
        let Ok(parsed) = parsed else {
            continue; // Already reported by the parser
        };

        for field in unknown_fields {
            issues.push(format!("`{file}` has an unknown field `{field}`"));
        }
        result.push((file, parsed));
    }

    result
}

/// Names are case-insensitive. Only one of the entries would end up in the bot.
fn check_duplicate_names<T>(
    entries: &[(String, T)],
    name: fn(&T) -> &str,
    issues: &mut Vec<String>,
) {
    let mut files_by_name: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (file, x) in entries {
        files_by_name
            .entry(name(x).to_lowercase())
            .or_default()
            .push(file);
    }

    for (name, files) in files_by_name {
        if files.len() > 1 {
            issues.push(format!(
                "The name \"{name}\" is used by multiple files: `{}`",
                files.join("`, `")
            ));
        }
    }
}

/// Characters only store the species ID, so it must lead to a single Pokémon.
fn check_species_ids(
    pokemon: &[(String, CustomPokemon)],
    data: &GameData,
    issues: &mut Vec<String>,
) {
    let mut files_by_id: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
    for (file, x) in pokemon {
        // Missing if it could not be parsed, which is already reported
        if let Some(parsed) = data.pokemon.get(&x.name.to_lowercase()) {
            if let Some(PokemonSpeciesId(id)) = x.species_id
                && id != parsed.species_id.0
            {
                issues.push(format!(
                    "`{file}` has the species_id {id}, but the bot uses the PokeAPI ID {} instead",
                    parsed.species_id.0
                ));
            }
            files_by_id
                .entry(parsed.species_id.0)
                .or_default()
                .push(file);
        }
    }

    for (id, files) in files_by_id {
        if files.len() > 1 {
            issues.push(format!(
                "The species ID {id} is used by multiple Pokémon: `{}`",
                files.join("`, `")
            ));
        }
    }
}

fn check_references(
    file: &str,
    pokemon: &CustomPokemon,
    data: &GameData,
    issues: &mut Vec<String>,
) {
    let moves = &pokemon.moves;
    let all_moves = [
        &moves.bronze,
        &moves.silver,
        &moves.gold,
        &moves.platinum,
        &moves.diamond,
        &moves.tm,
        &moves.tutor,
        &moves.egg,
    ];
    for x in all_moves.into_iter().flatten().flatten() {
        if !data.moves.contains_key(&x.to_lowercase()) {
            issues.push(format!("`{file}` has an unknown move \"{x}\""));
        }
    }

    let all_abilities = [
        &pokemon.ability1_override,
        &pokemon.ability2_override,
        &pokemon.ability_hidden_override,
    ];
    for x in all_abilities.into_iter().flatten() {
        if !data.abilities.contains_key(&x.to_lowercase()) {
            issues.push(format!("`{file}` has an unknown ability \"{x}\""));
        }
    }

    if let Some(PokemonSpeciesId(id)) = pokemon.evolves_from_override
        && !data
            .pokemon_by_database_id
            .contains_key(&PokemonSpeciesId(id))
    {
        issues.push(format!("`{file}` evolves from an unknown species ID {id}"));
    }
}

struct DirectoryEntry {
    name: String,
    is_dir: bool,
}

/// Sorted by name, without hidden files. Empty if the directory does not exist.
fn list_directory(path: &Path) -> Vec<DirectoryEntry> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };

    let mut result: Vec<DirectoryEntry> = entries
        .flatten()
        .map(|x| DirectoryEntry {
            name: x.file_name().to_string_lossy().into_owned(),
            is_dir: x.path().is_dir(),
        })
        .filter(|x| !x.name.starts_with('.'))
        .collect();
    result.sort_by(|a, b| a.name.cmp(&b.name));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::custom_data;
    use std::path::PathBuf;

    /// A dataset folder which is deleted at the end of the test.
    struct TestFolder(PathBuf);

    impl TestFolder {
        fn new(test_name: &str, files: &[(&str, &str)]) -> Self {
            let path = std::env::temp_dir().join(format!(
                "pokerole_validation_{test_name}_{}",
                std::process::id()
            ));
            for (file, content) in files {
                let file = path.join(file);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, content).unwrap();
            }
            Self(path)
        }

        /// Parses and checks the folder as a dataset without any base data.
        fn check(&self) -> Vec<String> {
            let (bundle, issues) = custom_data::parser::parse(&self.0);
            let data = crate::parser::custom_dataset_parser::parse_custom(
                &GameData::default(),
                1,
                "Test".into(),
                bundle,
                &Default::default(),
                issues,
            );
            check_dataset(&self.0, &data).issues
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const ABILITY: &str = r#"{"name": "Blaze", "description": "", "effect": ""}"#;

    fn pokemon(name: &str, species_id: u16, strength: &str, extra: &str) -> String {
        format!(
            r#"{{"name": "{name}", "species_id": {species_id}, "base_hp": 3, "strength": "{strength}",
            "dexterity": "1/3", "vitality": "1/3", "special": "1/3", "insight": "1/3",
            "type1_override": "Fire", "ability1_override": "Blaze",
            "height_override_in_meters": 1.0, "weight_override_in_kilograms": 1.0,
            {extra} "moves": {{"bronze": []}}}}"#
        )
    }

    #[test]
    fn valid_data_has_no_issues() {
        let folder = TestFolder::new(
            "valid",
            &[
                ("Abilities/Blaze.json", ABILITY),
                ("Pokedex/A.json", &pokemon("A", 50001, "1/3", "")),
                (
                    "Pokedex/B.json",
                    &pokemon("B", 50002, "1/3", r#""evolves_from_override": 50001,"#),
                ),
            ],
        );
        assert_eq!(Vec::<String>::new(), folder.check());
    }

    #[test]
    fn ignored_files_and_folders() {
        let folder = TestFolder::new(
            "files",
            &[
                ("Ability/Blaze.json", ABILITY),
                ("Abilities/Blaze,json", ABILITY),
                ("Blaze.json", ABILITY),
            ],
        );
        assert_eq!(
            vec![
                "`Abilities/Blaze,json` is not a .json file, so it is never loaded",
                "`Ability` is not a known data folder, so it is never loaded",
                "`Blaze.json` is not inside of a data folder, so it is never loaded",
            ],
            folder.check()
        );
    }

    #[test]
    fn duplicate_names() {
        let folder = TestFolder::new(
            "names",
            &[("Abilities/A.json", ABILITY), ("Abilities/B.json", ABILITY)],
        );
        assert_eq!(
            vec![
                "The name \"blaze\" is used by multiple files: `Abilities/A.json`, `Abilities/B.json`"
            ],
            folder.check()
        );
    }

    #[test]
    fn pokemon_with_mistakes() {
        let folder = TestFolder::new(
            "pokemon",
            &[
                (
                    "Pokedex/A.json",
                    &pokemon("A", 50001, "1/3", r#""type2_overide": "Water","#),
                ),
                (
                    "Pokedex/B.json",
                    &pokemon("B", 50001, "1/3", r#""evolves_from_override": 50009,"#),
                ),
            ],
        );
        assert_eq!(
            vec![
                "`Pokedex/A.json` has an unknown field `type2_overide`",
                "The species ID 50001 is used by multiple Pokémon: `Pokedex/A.json`, `Pokedex/B.json`",
                "`Pokedex/A.json` has an unknown ability \"Blaze\"",
                "`Pokedex/B.json` has an unknown ability \"Blaze\"",
                "`Pokedex/B.json` evolves from an unknown species ID 50009",
            ],
            folder.check()
        );
    }

    #[test]
    fn invalid_stats_are_reported() {
        for stat in ["3", "3/x", "4/2"] {
            let folder = TestFolder::new(
                "stats",
                &[
                    ("Abilities/Blaze.json", ABILITY),
                    ("Pokedex/A.json", &pokemon("A", 50001, stat, "")),
                ],
            );
            let issues = folder.check();
            assert_eq!(1, issues.len(), "{issues:?}");
            assert!(issues[0].contains(&format!("\"{stat}\"")), "{issues:?}");
        }
    }

    #[test]
    fn mapping() {
        let folder = TestFolder::new(
            "mapping",
            &[("a/Moves/x.json", ""), ("forgotten/Moves/x.json", "")],
        );
        let dataset = |name: &str, path: &str| CustomDataSet {
            name: name.into(),
            path: path.into(),
            server_id: 1,
            _fallback_id: None,
        };
        assert_eq!(
            vec![
                "Server ID 1 of B is already in use",
                "The folder `b` of B does not exist",
                "The folder `forgotten` is not listed in here, so it is never loaded",
            ],
            check_mapping(&folder.0, &[dataset("A", "a"), dataset("B", "b")])
        );
    }
}
