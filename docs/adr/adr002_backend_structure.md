# ADR 002: Structure of the backend and game data code

- **Status:** Accepted
- **Date:** 2026-12-01

## Context

[ADR 001](adr001_decoupling_from_discord.md) separates business logic from Discord, but does not say how `backend` is organised internally. So far each migrated use case has added modules directly to the crate root.

More is going to move there: characters, quests, guild settings and further money flows. The game data parsing and model code is also due to be rewritten.

## Decision

### `backend` is organised by domain

Slash commands, buttons and event handlers are different ways into the same use case (ADR 001, rule 8), so `backend` does not mirror that split. It also has no technical layers such as `services`, `models` or `repositories`, which would spread each feature over several places.

```
crates/backend/src/
  actor.rs     who is acting
  errors.rs
  rolls/       dice, attacks, successive actions, target selection
  money/       currencies, balances, wallets, transfers
  character/   creation, rewards, spar, GM experience, upgrades
  quest/       creation, signup, participants, completion
  guild/       settings, rules, Admin and GM roles
  encounter/   encounters and metronome
```

This is the target. A module or folder is added when its first use case moves.

1. **Dependencies between domains go one way.** `rolls` depends on no other domain. `character` may use `money`, and `quest` may use `character`, never the reverse.
2. **A use case owns its request, result, error and SQL.** A query moves to a shared place once a second use case needs it.
3. **Start flat.** A domain is a single file until it gets hard to navigate.
4. **A purchase belongs to what is bought.** A backpack upgrade lives in `character` and calls `money` within the same transaction.

### Game data gets its own crate

`crates/game_data` loads and checks the game data. It was created before the parser rewrite, which will restructure it into the stages load, resolve, layer and finalize.

- It has no Discord, SQL or environment access. The caller says where the data is.
- It may build texts with Discord markdown and emojis, as Discord stays the only frontend for the foreseeable future.
- It depends on no other crate of this project. `backend` may depend on it.
- It can be used on its own, in particular to verify data consistency in the CI of the data repository.

### Where upcoming work goes

| Work | Place |
|---|---|
| Button and select menu handling | `discord`, calling the same functions as the commands |
| Flows with confirmation | `quote_…` and `apply_…` functions in the domain |
| Configurable Admin and GM roles | `guild` stores them, `discord` turns a member's roles into an `Actor` |
| Monthly reset and backups | logic in `backend` with `now` passed in, scheduling in `discord` |

## Alternatives considered

- **Technical layers.** Rejected: a change to one feature would touch several folders.
- **Mirroring `discord`'s commands and interactions.** Rejected: both call the same use cases.
- **Game data as a module in `backend`.** Rejected: the compiler would not keep SQL out, it could not be used on its own as easily, and building its tests would need the `sqlx` database setup.
- **A crate per domain.** Not needed for now: more setup without a use for the separate crates.

## Consequences

- Where new code goes follows from the feature it belongs to.
- The direction of dependencies between domains is only a convention, the compiler does not enforce it.
- `game_data` is one more crate, which has to be added to `members` and `default-members`.

## Migration

1. Move the existing modules into their domains in a PR which only moves code, once no other open work touches them. `Actor` moves from the wallet module to its own file.
2. Move the game data into `game_data`, then rewrite the parser.
3. Place other code in its domain when it moves to `backend`.
