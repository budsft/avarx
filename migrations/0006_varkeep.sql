-- Plans became tasks in the Varkeep: what somebody wants to have done one day,
-- in a few sentences. How to do it is planned when the work begins.

-- How many of them a project ever got, so that no number is given twice.
ALTER TABLE projects ADD COLUMN tasks INTEGER NOT NULL DEFAULT 0;

CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'doing', 'done')),
    -- What came out of it, or what is in the way.
    note TEXT NOT NULL DEFAULT '',
    -- When its text last changed. An AI only changes what an AI has written.
    written_at INTEGER NOT NULL,
    written_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    written_via TEXT NOT NULL DEFAULT '',
    -- When its state last changed.
    updated_at INTEGER NOT NULL,
    updated_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    updated_via TEXT NOT NULL DEFAULT '',
    UNIQUE (project_id, number)
) STRICT;

-- A plan keeps its number and its text. The boxes of steps that were done are
-- ticked in it, and what was noted on the way stands below.
WITH RECURSIVE
finished AS (
    SELECT plan_id, text, ROW_NUMBER() OVER (PARTITION BY plan_id ORDER BY position) AS nth
      FROM steps WHERE state = 'done'
),
ticked(plan_id, nth, body) AS (
    SELECT id, 0, body || char(10) FROM plans
     UNION ALL
    SELECT t.plan_id, f.nth,
           replace(t.body, '[ ] ' || f.text || char(10), '[x] ' || f.text || char(10))
      FROM ticked t JOIN finished f ON f.plan_id = t.plan_id AND f.nth = t.nth + 1
),
noted(plan_id, kind, place, line) AS (
    SELECT plan_id, 0, position, '- ' || text || ': ' || replace(note, char(10), ' ')
      FROM steps WHERE note <> ''
     UNION ALL
    SELECT plan_id, 1, at, '- ' || replace(text, char(10), ' ') FROM plan_notes
)
INSERT INTO tasks(project_id, number, title, body, state, written_at, written_by, written_via,
                  updated_at, updated_by, updated_via)
SELECT p.project_id, p.id, p.title,
       trim((SELECT rtrim(body, char(10)) FROM ticked WHERE plan_id = p.id ORDER BY nth DESC LIMIT 1)
            || COALESCE((SELECT char(10) || char(10) || 'Notes:' || char(10) || char(10)
                                || group_concat(line, char(10) ORDER BY kind, place)
                           FROM noted WHERE plan_id = p.id), ''), char(10)),
       CASE WHEN p.state IN ('draft', 'ready') THEN 'open' ELSE p.state END,
       p.updated_at, p.updated_by, p.drafted_via,
       COALESCE(p.finished_at, s.updated_at, p.updated_at),
       CASE WHEN s.id IS NULL THEN p.updated_by ELSE s.updated_by END,
       COALESCE(s.updated_via, p.drafted_via)
  FROM plans p LEFT JOIN steps s ON s.id = (
       SELECT id FROM steps WHERE plan_id = p.id AND updated_at IS NOT NULL
        ORDER BY updated_at DESC, id DESC LIMIT 1);

UPDATE projects
   SET tasks = COALESCE((SELECT MAX(number) FROM tasks WHERE project_id = projects.id), 0);

DROP TABLE plan_notes;
DROP TABLE steps;
DROP TABLE plans;

-- A task does not steer an AI, so nobody has to suggest changes to one.
DELETE FROM suggestions WHERE target = 'plan';

UPDATE activity SET action = 'added-task' WHERE action = 'added-plan';
UPDATE activity SET action = 'finished-task' WHERE action = 'finished-plan';
DELETE FROM activity WHERE action = 'finished-steps';
