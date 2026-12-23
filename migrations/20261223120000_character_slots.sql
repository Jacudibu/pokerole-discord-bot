-- See SlotFormula in crates/backend/src/character/slots.rs for the possible values.
ALTER TABLE guild
    ADD COLUMN character_slot_formula INTEGER NOT NULL DEFAULT 1;
ALTER TABLE user_in_guild
    ADD COLUMN bonus_character_slots INTEGER NOT NULL DEFAULT 0;
