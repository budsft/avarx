-- Pages that became sensitive left the titles from before on the front page.
UPDATE activity SET subject = 'a sensitive page'
 WHERE action = 'wrote' AND EXISTS (
    SELECT 1 FROM pages p
     WHERE p.project_id = activity.project_id AND p.sensitive = 1
       AND (p.title = activity.subject OR EXISTS (
            SELECT 1 FROM page_versions v WHERE v.page_id = p.id AND v.title = activity.subject)));
