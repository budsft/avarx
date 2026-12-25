-- People ---------------------------------------------------------------------

CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT NOT NULL,
    -- How the app looks for this person; the application validates it.
    look TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE workspaces (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    -- How many pieces the Vardrobe ever got, so that no number is given twice.
    pieces INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE members (
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('viewer', 'editor', 'owner')),
    created_at INTEGER NOT NULL,
    PRIMARY KEY (workspace_id, user_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX members_user ON members(user_id);

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    token_hash BLOB NOT NULL UNIQUE,
    user_agent TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT;

-- What an AI signs in with. It acts for one person in one workspace, and never
-- with more rights than that person has.
CREATE TABLE tokens (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    access TEXT NOT NULL CHECK (access IN ('read', 'write')),
    sensitive INTEGER NOT NULL DEFAULT 0 CHECK (sensitive IN (0, 1)),
    token_hash BLOB NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    last_used_at INTEGER,
    -- The program that used it last, as it introduced itself.
    client TEXT NOT NULL DEFAULT ''
) STRICT;

-- Projects -------------------------------------------------------------------

-- `*_by` is the person and `*_via` the name of the token, or nothing when the
-- person did it in the browser. Both stay readable after a token is revoked.
CREATE TABLE projects (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    slug TEXT NOT NULL,
    name TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    repo_url TEXT NOT NULL DEFAULT '',
    -- The repository without scheme, account or ending, to recognise it again.
    repo_key TEXT,
    commit_id TEXT NOT NULL DEFAULT '',
    scanned_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (workspace_id, slug)
) STRICT;

CREATE INDEX projects_repo ON projects(workspace_id, repo_key) WHERE repo_key IS NOT NULL;

-- Where each person keeps a project, so that an AI finds its way to it.
CREATE TABLE folders (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, user_id, path)
) STRICT, WITHOUT ROWID;

CREATE TABLE activity (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    via TEXT NOT NULL DEFAULT '',
    action TEXT NOT NULL,
    subject TEXT NOT NULL DEFAULT '',
    count INTEGER NOT NULL DEFAULT 1,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX activity_recent ON activity(workspace_id, at DESC);

-- Map ------------------------------------------------------------------------

CREATE TABLE regions (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    -- A folder stands in for a region until an AI or a person names one.
    origin TEXT NOT NULL CHECK (origin IN ('folder', 'ai', 'person')),
    -- Its place in the palette, which it keeps for good.
    tone INTEGER NOT NULL DEFAULT 0,
    x REAL NOT NULL DEFAULT 0,
    y REAL NOT NULL DEFAULT 0,
    r REAL NOT NULL DEFAULT 0,
    UNIQUE (project_id, key)
) STRICT;

-- Files, the names inside them, and things outside the code that it talks to.
CREATE TABLE nodes (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    -- 'src/db.rs', 'src/db.rs#Db::open', or 'outside:github'.
    key TEXT NOT NULL,
    parent_id INTEGER REFERENCES nodes(id) ON DELETE CASCADE,
    -- Files and outside things only; names are where their file is.
    region_id INTEGER REFERENCES regions(id) ON DELETE SET NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    language TEXT NOT NULL DEFAULT '',
    line INTEGER NOT NULL DEFAULT 0,
    lines INTEGER NOT NULL DEFAULT 0,
    is_public INTEGER NOT NULL DEFAULT 0,
    is_test INTEGER NOT NULL DEFAULT 0,
    is_entry INTEGER NOT NULL DEFAULT 0,
    hash TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL DEFAULT '',
    described_at INTEGER,
    -- What the file was when it was described. If it differs, the text may be old.
    described_hash TEXT NOT NULL DEFAULT '',
    -- Files: on the map. Names: from the middle of their file.
    x REAL NOT NULL DEFAULT 0,
    y REAL NOT NULL DEFAULT 0,
    r REAL NOT NULL DEFAULT 0,
    UNIQUE (project_id, key)
) STRICT;

CREATE INDEX nodes_parent ON nodes(parent_id);
CREATE INDEX nodes_region ON nodes(region_id);

CREATE TABLE links (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    from_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    to_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL CHECK (origin IN ('scan', 'ai', 'person')),
    UNIQUE (from_id, to_id, kind)
) STRICT;

CREATE INDEX links_project ON links(project_id);
CREATE INDEX links_to ON links(to_id);

-- Wiki -----------------------------------------------------------------------

CREATE TABLE pages (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    sensitive INTEGER NOT NULL DEFAULT 0 CHECK (sensitive IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    UNIQUE (project_id, slug)
) STRICT;

-- What a page said before each change, because an AI may write without asking.
CREATE TABLE page_versions (
    id INTEGER PRIMARY KEY,
    page_id INTEGER NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    at INTEGER NOT NULL,
    user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    via TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX page_versions_page ON page_versions(page_id, at DESC);

-- What steers an AI: rules, skills, plans and routines -------------------------

-- An AGENTS.md. Without a project it holds for all of them.
CREATE TABLE rules (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE UNIQUE INDEX rules_global ON rules(workspace_id) WHERE project_id IS NULL;
CREATE UNIQUE INDEX rules_project ON rules(project_id) WHERE project_id IS NOT NULL;

CREATE TABLE skills (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    UNIQUE (workspace_id, name)
) STRICT;

CREATE TABLE skill_files (
    skill_id INTEGER NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    content TEXT NOT NULL,
    PRIMARY KEY (skill_id, path)
) STRICT, WITHOUT ROWID;

CREATE TABLE plans (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL CHECK (state IN ('draft', 'ready', 'doing', 'done')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    finished_at INTEGER
) STRICT;

CREATE INDEX plans_project ON plans(project_id);

-- The `- [ ]` lines of a plan's text, in order.
CREATE TABLE steps (
    id INTEGER PRIMARY KEY,
    plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    text TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'todo' CHECK (state IN ('todo', 'doing', 'done', 'blocked')),
    note TEXT NOT NULL DEFAULT '',
    updated_at INTEGER,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX steps_plan ON steps(plan_id, position);

CREATE TABLE plan_notes (
    id INTEGER PRIMARY KEY,
    plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    at INTEGER NOT NULL,
    user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    via TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX plan_notes_plan ON plan_notes(plan_id, at);

CREATE TABLE routines (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    slug TEXT NOT NULL,
    name TEXT NOT NULL,
    body TEXT NOT NULL,
    every TEXT NOT NULL CHECK (every IN ('day', 'week', 'month', 'asked')),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    -- Otherwise only those in routine_projects.
    all_projects INTEGER NOT NULL DEFAULT 1 CHECK (all_projects IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    UNIQUE (workspace_id, slug)
) STRICT;

CREATE TABLE routine_projects (
    routine_id INTEGER NOT NULL REFERENCES routines(id) ON DELETE CASCADE,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    PRIMARY KEY (routine_id, project_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE runs (
    id INTEGER PRIMARY KEY,
    routine_id INTEGER NOT NULL REFERENCES routines(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    via TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX runs_routine ON runs(routine_id, started_at DESC);

CREATE TABLE results (
    id INTEGER PRIMARY KEY,
    run_id INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    state TEXT NOT NULL DEFAULT 'waiting'
        CHECK (state IN ('waiting', 'fine', 'fixed', 'attention', 'skipped')),
    summary TEXT NOT NULL DEFAULT '',
    links TEXT NOT NULL DEFAULT '[]',
    at INTEGER,
    -- When a person said that they have dealt with it.
    settled_at INTEGER,
    UNIQUE (run_id, project_id)
) STRICT;

-- Changes an AI would like to make to any of the above. A person decides.
CREATE TABLE suggestions (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    target TEXT NOT NULL CHECK (target IN ('rules', 'skill', 'plan', 'routine')),
    -- The skill, plan or routine to change, or nothing for a new one.
    target_id INTEGER,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    -- The text it was written against, to notice when that has changed.
    based_on TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'accepted', 'declined')),
    created_at INTEGER NOT NULL,
    user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
    via TEXT NOT NULL DEFAULT '',
    decided_at INTEGER,
    decided_by INTEGER REFERENCES users(id) ON DELETE SET NULL
) STRICT;

CREATE INDEX suggestions_open ON suggestions(workspace_id, state, created_at);

-- Vardrobe -------------------------------------------------------------------

CREATE TABLE pieces (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
    -- Still there when the project is gone.
    project_name TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    how_to TEXT NOT NULL DEFAULT '',
    html TEXT NOT NULL DEFAULT '',
    css TEXT NOT NULL DEFAULT '',
    js TEXT NOT NULL DEFAULT '',
    -- What it is shown on.
    stage TEXT NOT NULL DEFAULT 'light' CHECK (stage IN ('light', 'dark')),
    picture BLOB,
    picture_type TEXT NOT NULL DEFAULT '',
    source_path TEXT NOT NULL DEFAULT '',
    source_commit TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    UNIQUE (workspace_id, number)
) STRICT;

CREATE TABLE piece_tags (
    piece_id INTEGER NOT NULL REFERENCES pieces(id) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    PRIMARY KEY (piece_id, tag)
) STRICT, WITHOUT ROWID;

-- The original code, as it was in the project.
CREATE TABLE piece_files (
    piece_id INTEGER NOT NULL REFERENCES pieces(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    path TEXT NOT NULL,
    content TEXT NOT NULL,
    PRIMARY KEY (piece_id, path)
) STRICT;

-- Which projects took a piece.
CREATE TABLE piece_uses (
    piece_id INTEGER NOT NULL REFERENCES pieces(id) ON DELETE CASCADE,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    via TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (piece_id, project_id)
) STRICT, WITHOUT ROWID;
