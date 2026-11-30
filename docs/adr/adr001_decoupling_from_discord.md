# ADR 001: Decoupling business logic from Discord

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

We want to test more of the bot locally and in CI. Much of its behaviour is currently tied to serenity and poise: at the time of writing, 107 of 158 source files mention one of them. Commands often validate, access the database, build messages and call Discord in the same function, taking the poise context as input.

Some logic is already separated and tested, such as `execute_create_wallet` and `persist_signup`.

Existing database tests also depend on the external game data repositories, because `database_mocks::create_mock::data` parses all game data, even for wallet tests.

## Decision

Commands extract what they need from the poise context, call internal business functions, and turn the returned result into a message.

```
slash command / button / event handler    (serenity, poise)
  1. extract inputs
  2. call business function  ---------->  business logic (no serenity, no poise)
  3. render result           <----------  typed result or typed error
  4. reply, log, update posts
```

Rules:

1. **Narrow inputs.** Business functions take what they use, such as `&Pool<Sqlite>` or a specific game data catalog, not `&Data` or a context.
2. **Facts, not strings.** Each use case returns its own result type and typed errors. There is no generic response type. Rendering a message is a separate, pure function.
3. **Commit inside the business function.** Replies, action logs and post updates happen afterwards, so no Discord call runs inside a transaction.
4. **Permission rules belong to the business logic.** Pass something like `Actor { user_id, is_gm }` instead of `User` or `Member`.
5. **Interactive flows are split into steps**, for example `quote_upgrade()` and `apply_upgrade(quote)`. The Discord layer handles buttons and timeouts. Applying rechecks that the quote still holds.
6. **Randomness and time are injected**, as `&mut impl Rng` and `now`.
7. **Traits are used sparingly.** Where logic needs Discord midway (nickname lookups, background jobs that post and then act on the result), define a small trait of our own and fake it in tests.
8. **One entry point per use case.** Slash commands, button handlers and event handlers call the same business function.

### Crate split

The boundary is a crate boundary, so the compiler enforces it. The layout was set up right after the proof of concept.

```
crates/discord   binary: main.rs and migrated commands
  ├── existing code (library in `src/`, current package name)
  │     └── crates/backend   (once it needs something from there)
  └── crates/backend         game and server logic, persistence; no serenity or poise
```

- The crates are named `backend` and `discord`, without a `pokerole-` prefix. Both set `publish = false`.
- Code moves into them only once it is cleaned up. Anything moved into `backend` must bring clean dependencies with it.
- The existing code becomes a library below `discord`, which can then use its shared helpers and `Data` (poise needs one `Data` type for all commands). The existing code never depends on `discord`.
- Shared helpers move to `discord` once nothing left in the existing code needs them. The existing library disappears when it is empty.

Things to keep in mind:

- `main.rs` in `discord` assembles the command list from old and migrated commands. The `restricted_commands_are_slash_only` test runs against that combined list.
- `src/lib.rs` re-exports exactly what `discord` uses from the existing code.
- The binary is named `pokerole-discord-bot`, so it shares its crate name with the library. The log filter for `pokerole_discord_bot` covers both; `backend` has its own entry.
- `#[sqlx::test]` in `backend` needs `migrations = "../../migrations"`.
- New crates must be added to `default-members` as well as `members`.

## Alternatives considered

- **Mock poise's `Context` or serenity as a whole.** Rejected: the logic would stay coupled to both libraries.
- **Rewrite everything at once.** Rejected: use cases can be moved one at a time.
- **Only add a `backend` crate and keep the existing package as the Discord side.** Less setup, but no clear line between cleaned-up and old Discord code.

## Consequences

- Business logic can be tested without a Discord connection, and without game data where it does not need it.
- Button, event and command handlers can share behaviour.
- Each use case needs some extra code for its inputs, result, errors and rendering.
- Old and new styles will coexist during the migration.
- After the split, there is temporarily a third crate holding the existing code.
- Command registration, Discord permissions and components still need an occasional manual check on a test server.

## Migration

1. Stop the existing database tests from loading game data.
2. Move money and character flows first.
3. Add a small game data fixture, ideally together with the parser rewrite.
4. Move the rest when it is touched.
5. ~~Split into the `backend` and `discord` crates.~~ Done early, together with the proof of concept.

## Proof of concept

Proposed first slice: `/withdraw`. It covers a permission rule, a transaction, a user-facing error, a rendered reply and follow-up Discord effects, and needs no game data. It should start after [PR #6](https://github.com/Jacudibu/pokerole-discord-bot-private/pull/6), which changes the same file, is merged or rejected.

It succeeds if:

- tests cover an owner, a GM who is not an owner, an unauthorised user, insufficient funds (balances unchanged) and the rendered success message;
- those tests pass with `POKEMON_API`, `POKEROLE_DATA` and `CUSTOM_DATA` unset (`DATABASE_URL` is still needed to compile the `sqlx` queries);
- the business logic has no direct or indirect use of serenity or poise;
- messages and behaviour are unchanged, confirmed by a manual run on a test server.

Afterwards, review whether the extra code was worth it and simplify the pattern if not. This slice does not exercise multi-step flows, injected randomness or Discord traits.
