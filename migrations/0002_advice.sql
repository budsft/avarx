-- What an AI thinks of a project, in pieces that people take up one by one.

-- How many of them a project ever got, so that no number is given twice.
ALTER TABLE projects ADD COLUMN advice INTEGER NOT NULL DEFAULT 0;

CREATE TABLE advice (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    weight TEXT NOT NULL CHECK (weight IN ('fix', 'improve', 'know')),
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    -- What it is about: keys on the map, in JSON.
    places TEXT NOT NULL DEFAULT '[]',
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'doing', 'done', 'dropped')),
    -- What came out of it, or why nothing will.
    note TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    created_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    created_via TEXT NOT NULL DEFAULT '',
    -- When its state last changed.
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    UNIQUE (project_id, number)
) STRICT;
