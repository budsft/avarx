-- Which AI a draft is from, until a person takes it over. Until then, no AI
-- begins with it.
ALTER TABLE plans ADD COLUMN drafted_via TEXT NOT NULL DEFAULT '';
