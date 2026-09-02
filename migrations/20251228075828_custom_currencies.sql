CREATE TABLE currency
(
    id       INTEGER NOT NULL,
    guild_id INTEGER NOT NULL,
    name     TEXT    NOT NULL,
    emoji    TEXT    NOT NULL,

    UNIQUE (guild_id, name),
    PRIMARY KEY (id),
    FOREIGN KEY (guild_id) REFERENCES guild (id) ON DELETE CASCADE
);

CREATE TABLE currency_character
(
    character_id INTEGER NOT NULL,
    currency_id  INTEGER NOT NULL,
    amount       INTEGER NOT NULL,

    PRIMARY KEY (character_id, currency_id),
    FOREIGN KEY (character_id) REFERENCES character (id) ON DELETE CASCADE,
    FOREIGN KEY (currency_id) REFERENCES currency (id) ON DELETE CASCADE
);

CREATE TABLE currency_wallet
(
    wallet_id   INTEGER NOT NULL,
    currency_id INTEGER NOT NULL,
    amount      INTEGER NOT NULL,

    PRIMARY KEY (wallet_id, currency_id),
    FOREIGN KEY (wallet_id) REFERENCES wallet (id) ON DELETE CASCADE,
    FOREIGN KEY (currency_id) REFERENCES currency (id) ON DELETE CASCADE
);

ALTER TABLE guild
    DROP COLUMN money;
ALTER TABLE guild
    ADD COLUMN default_currency_id INTEGER
        REFERENCES currency (id);

-- Migrate character Money
INSERT INTO currency(guild_id, name, emoji)
SELECT id, "Poké", "<:poke_coin:1120237132200546304>"
FROM guild;

INSERT INTO currency_character (character_id, currency_id, amount)
SELECT affected_character.id,
       affected_currency.id,
       affected_character.money
FROM character affected_character
         JOIN currency affected_currency
              ON affected_currency.guild_id = affected_character.guild_id
WHERE affected_character.money > 0;

ALTER TABLE character
    DROP COLUMN money;

-- Persist default currency
-- noinspection SqlWithoutWhere
UPDATE guild
SET default_currency_id = (SELECT c.id
                           FROM currency c
                           WHERE c.guild_id = guild.id);

-- Migrate wallet Money
INSERT INTO currency_wallet (wallet_id, currency_id, amount)
SELECT affected_wallet.id,
       affected_currency.id,
       affected_wallet.money
FROM wallet affected_wallet
         JOIN currency affected_currency
              ON affected_currency.guild_id = affected_wallet.guild_id
WHERE affected_wallet.money > 0;

ALTER TABLE wallet
    DROP COLUMN money;

-- Migrate character Battle Points
INSERT INTO currency(guild_id, name, emoji)
SELECT id, "Battle Points", "<:battle_point:1202570025802661938>"
FROM guild;

INSERT INTO currency_character (character_id, currency_id, amount)
SELECT acharacter.id,
       acurrency.id,
       acharacter.battle_points
FROM character acharacter
         JOIN currency acurrency
              ON acurrency.guild_id = acharacter.guild_id
WHERE acurrency.name like "Battle Points"
  AND acharacter.battle_points > 0;

ALTER TABLE character
    DROP COLUMN battle_points;

