//! Wild Pokémon for encounters.

use crate::character::limit_breaks::LimitBreakRule;
use crate::character::stats::available_combat_points;
use game_data::enums::{CombatOrSocialStat, Gender, MysteryDungeonRank, Stat};
use game_data::r#move::Move;
use game_data::pokemon::Pokemon;
use game_data::pokemon_abilities::PokemonAbilities;
use game_data::pokemon_types::PokemonTypes;
use rand::prelude::IteratorRandom;
use rand::{Rng, RngExt};

const MAX_SOCIAL_STAT: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SocialStats {
    pub tough: u8,
    pub cool: u8,
    pub beauty: u8,
    pub clever: u8,
    pub cute: u8,
}

#[derive(Debug)]
pub struct WildPokemon {
    pub name: String,
    pub gender: Gender,
    pub types: PokemonTypes,
    pub level: u8,
    pub rank: MysteryDungeonRank,
    pub ability: String,
    pub hp: u8,
    pub will: u8,
    pub strength: u8,
    pub dexterity: u8,
    pub vitality: u8,
    pub special: u8,
    pub insight: u8,
    pub social: SocialStats,
    pub moves: Vec<String>,
}

/// Rolls up `amount` wild Pokémon of the same species and level.
pub fn generate_encounter(
    pokemon: &Pokemon,
    level: u8,
    amount: u8,
    limit_break_rule: LimitBreakRule,
    rng: &mut impl Rng,
) -> Vec<WildPokemon> {
    (0..amount)
        .map(|_| WildPokemon::generate(pokemon, level, limit_break_rule, rng))
        .collect()
}

impl WildPokemon {
    fn generate(
        pokemon: &Pokemon,
        level: u8,
        limit_break_rule: LimitBreakRule,
        rng: &mut impl Rng,
    ) -> Self {
        let rank = MysteryDungeonRank::from_level(level);
        let mut result = WildPokemon {
            name: pokemon.name.clone(),
            gender: random_gender(rng),
            types: pokemon.types.clone(),
            level,
            rank,
            ability: random_ability(&pokemon.abilities, rng),
            hp: 0,
            will: 0,
            strength: pokemon.strength.min,
            dexterity: pokemon.dexterity.min,
            vitality: pokemon.vitality.min,
            special: pokemon.special.min,
            insight: pokemon.insight.min,
            social: random_social_stats(rank.social_stat_points(), rng),
            moves: Vec::new(),
        };

        result.distribute_combat_points(pokemon, limit_break_rule, rng);

        result.hp = (pokemon.base_hp + result.vitality) * 2;
        result.will = result.insight + 2;

        let available_moves = pokemon
            .moves
            .by_pokerole_rank
            .iter()
            .filter(|x| x.rank <= result.rank)
            .map(|x| x.name.clone());

        let move_count = result.insight + 2;
        result.moves = available_moves.sample(rng, move_count as usize);

        result
    }

    fn distribute_combat_points(
        &mut self,
        pokemon: &Pokemon,
        limit_break_rule: LimitBreakRule,
        rng: &mut impl Rng,
    ) {
        let all_stats = [
            Stat::Strength,
            Stat::Vitality,
            Stat::Dexterity,
            Stat::Special,
            Stat::Insight,
        ];
        let mut non_maxed_stats = all_stats.to_vec();
        let mut remaining_stat_points = available_combat_points(i64::from(self.level));
        while remaining_stat_points > 0
            && let Some(&stat) = non_maxed_stats.iter().choose(rng)
        {
            self.increase_stat(&stat);

            if self.get_stat(&stat) == pokemon.get_stat(&stat).max {
                non_maxed_stats.retain(|x| *x != stat);
            }
            remaining_stat_points -= 1;
        }

        let limit_breaks = random_limit_breaks(remaining_stat_points, limit_break_rule, rng);
        for (stat, count) in all_stats.iter().zip(limit_breaks) {
            for _ in 0..count {
                self.increase_stat(stat);
            }
        }
    }

    pub fn calculate_accuracy(&self, m: &Move) -> u8 {
        let mut result = 0;
        if let Some(acc) = m.accuracy1 {
            result += self.get_die_count_for_stat(acc);
        }

        if m.accuracy2.is_some() {
            result += self.rank.die_count();
        }

        result
    }

    pub fn calculate_damage(&self, m: &Move) -> u8 {
        let mut result = m.power;
        if let Some(stat) = m.damage1 {
            result += self.get_stat(&stat);
        }

        if m.happiness_damage.is_some() {
            result += self.rank.die_count();
        }

        result
    }

    fn increase_stat(&mut self, stat: &Stat) {
        match stat {
            Stat::Strength => self.strength += 1,
            Stat::Dexterity => self.dexterity += 1,
            Stat::Vitality => self.vitality += 1,
            Stat::Special => self.special += 1,
            Stat::Insight => self.insight += 1,
            _ => panic!("Unexpected combat stat: {}", stat),
        };
    }

    fn get_stat(&self, stat: &Stat) -> u8 {
        match stat {
            Stat::Strength => self.strength,
            Stat::Dexterity => self.dexterity,
            Stat::Vitality => self.vitality,
            Stat::Special => self.special,
            Stat::Insight => self.insight,
            Stat::Copy => 0,
            Stat::StrengthOrSpecial => {
                if self.strength > self.special {
                    self.strength
                } else {
                    self.special
                }
            }
            Stat::Rank => self.rank.die_count(),
            Stat::StrengthPlusRank => self.strength + self.rank.die_count(),
            Stat::StrengthMinusRank => self.strength - self.rank.die_count(),
        }
    }

    fn get_die_count_for_stat(&self, acc: CombatOrSocialStat) -> u8 {
        match acc {
            CombatOrSocialStat::Strength => self.strength,
            CombatOrSocialStat::Dexterity => self.dexterity,
            CombatOrSocialStat::Vitality => self.vitality,
            CombatOrSocialStat::Special => self.special,
            CombatOrSocialStat::Insight => self.insight,
            CombatOrSocialStat::VitalityOrInsight => self.insight.max(self.vitality),
            CombatOrSocialStat::HP => self.hp,
            CombatOrSocialStat::Tough => self.social.tough,
            CombatOrSocialStat::Cool => self.social.cool,
            CombatOrSocialStat::Beauty => self.social.beauty,
            CombatOrSocialStat::Clever => self.social.clever,
            CombatOrSocialStat::Cute => self.social.cute,
            CombatOrSocialStat::Brawl => self.rank.die_count(),
            CombatOrSocialStat::Channel => self.rank.die_count(),
            CombatOrSocialStat::Clash => self.rank.die_count(),
            CombatOrSocialStat::Evasion => self.rank.die_count(),
            CombatOrSocialStat::Alert => self.rank.die_count(),
            CombatOrSocialStat::Athletic => self.rank.die_count(),
            CombatOrSocialStat::Nature => self.rank.die_count(),
            CombatOrSocialStat::Stealth => self.rank.die_count(),
            CombatOrSocialStat::Allure => self.rank.die_count(),
            CombatOrSocialStat::Etiquette => self.rank.die_count(),
            CombatOrSocialStat::Intimidate => self.rank.die_count(),
            CombatOrSocialStat::Perform => self.rank.die_count(),
            CombatOrSocialStat::Will => self.rank.die_count(),
            CombatOrSocialStat::Copied => 0,
            CombatOrSocialStat::ToughOrCute => self.social.tough.max(self.social.cute),
            CombatOrSocialStat::MissingBeauty => MAX_SOCIAL_STAT - self.social.beauty,
            CombatOrSocialStat::BrawlOrChannel => self.rank.die_count(),
            CombatOrSocialStat::Varies => self.rank.die_count(),
            CombatOrSocialStat::Medicine => self.rank.die_count(),
            CombatOrSocialStat::Empathy => self.rank.die_count(),
            CombatOrSocialStat::Rank => self.rank.die_count(),
        }
    }
}

fn random_gender(rng: &mut impl Rng) -> Gender {
    // TODO: Use official gender ratio, lul.
    // Also, genderless critters.
    if rng.random_bool(0.5) {
        Gender::Male
    } else {
        Gender::Female
    }
}

fn random_ability(abilities: &PokemonAbilities, rng: &mut impl Rng) -> String {
    let roll = rng.random_range(0..100);
    if roll > 95
        && let Some(result) = &abilities.hidden_ability
    {
        return result.clone();
    }

    if roll > 43
        && let Some(result) = &abilities.ability2
    {
        return result.clone();
    }

    abilities.ability1.clone()
}

/// Spends the points on limit breaks of random stats, until none of them is affordable anymore.
/// At least one point is always left over.
fn random_limit_breaks(mut points: i64, rule: LimitBreakRule, rng: &mut impl Rng) -> [i64; 5] {
    let mut limit_breaks = [0; 5];
    while let Some(index) = (0..limit_breaks.len())
        .filter(|index| points > rule.next_cost(&limit_breaks, *index))
        .choose(rng)
    {
        points -= rule.next_cost(&limit_breaks, index);
        limit_breaks[index] += 1;
    }
    limit_breaks
}

/// Every social stat starts at 1.
fn random_social_stats(points: u8, rng: &mut impl Rng) -> SocialStats {
    let mut values = [1u8; 5];
    for _ in 0..points {
        let non_maxed = values.iter_mut().filter(|x| **x < MAX_SOCIAL_STAT);
        if let Some(value) = non_maxed.choose(rng) {
            *value += 1;
        }
    }

    let [tough, cool, beauty, clever, cute] = values;
    SocialStats {
        tough,
        cool,
        beauty,
        clever,
        cute,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn social_points_are_all_spent() {
        let stats = random_social_stats(6, &mut rand::rng());

        let total = stats.tough + stats.cool + stats.beauty + stats.clever + stats.cute;
        assert_eq!(11, total);
    }

    #[test]
    fn social_stats_stop_at_the_maximum() {
        let stats = random_social_stats(100, &mut rand::rng());

        let max = SocialStats {
            tough: 5,
            cool: 5,
            beauty: 5,
            clever: 5,
            cute: 5,
        };
        assert_eq!(max, stats);
    }

    #[test]
    fn limit_breaks_need_points() {
        for rule in [LimitBreakRule::SharedBetweenStats, LimitBreakRule::PerStat] {
            for points in 0..=2 {
                assert_eq!([0; 5], random_limit_breaks(points, rule, &mut rand::rng()));
            }
        }
    }

    #[test]
    fn limit_breaks_get_more_expensive_according_to_the_rule() {
        for _ in 0..50 {
            // Shared costs are 2 + 3 + 4, the next one would be 5.
            let shared =
                random_limit_breaks(10, LimitBreakRule::SharedBetweenStats, &mut rand::rng());
            assert_eq!(3, shared.iter().sum::<i64>());

            let rule = LimitBreakRule::PerStat;
            let per_stat = random_limit_breaks(30, rule, &mut rand::rng());
            let left = 30 - per_stat.iter().sum::<i64>() - rule.extra_points(&per_stat);
            assert!(left > 0, "{per_stat:?}");
            assert!(
                (0..5).all(|index| left <= rule.next_cost(&per_stat, index)),
                "{per_stat:?}"
            );
        }
    }

    #[test]
    fn the_only_ability_is_always_picked() {
        let abilities = PokemonAbilities {
            ability1: "Overgrow".to_string(),
            ability2: None,
            hidden_ability: None,
            event_abilities: None,
        };

        for _ in 0..50 {
            assert_eq!("Overgrow", random_ability(&abilities, &mut rand::rng()));
        }
    }
}
