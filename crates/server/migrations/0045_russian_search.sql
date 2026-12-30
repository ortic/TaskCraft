-- Russian workspaces search with Russian word forms.
CREATE OR REPLACE FUNCTION tc_search_lang(ws uuid) RETURNS regconfig LANGUAGE sql STABLE AS $$
    SELECT (CASE (SELECT settings->>'defaultLanguage' FROM workspaces WHERE id = ws)
        WHEN 'de' THEN 'german' WHEN 'de-x-du' THEN 'german'
        WHEN 'fr' THEN 'french' WHEN 'it' THEN 'italian' WHEN 'ru' THEN 'russian' ELSE 'english' END)::regconfig
$$;
