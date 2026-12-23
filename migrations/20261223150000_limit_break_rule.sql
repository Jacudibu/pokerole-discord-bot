-- See LimitBreakRule in crates/backend/src/character/limit_breaks.rs for the possible values.
ALTER TABLE guild
    ADD COLUMN limit_break_rule INTEGER NOT NULL DEFAULT 1;
