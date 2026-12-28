-- Links that let somebody into a workspace, once and for a few days.
CREATE TABLE invitations (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('viewer', 'editor', 'owner')),
    -- Whom it is for, to tell several apart.
    note TEXT NOT NULL DEFAULT '',
    token_hash BLOB NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    created_by INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
) STRICT;

CREATE INDEX invitations_workspace ON invitations(workspace_id);

-- They are opened at `/join`, so a project cannot have this address any more.
UPDATE OR IGNORE projects SET slug = 'join-' || id WHERE slug = 'join';
