-- Deletes what the current tenant's moderators did more than `keep_days` ago, and returns how many there were. What
-- still holds stays: a ban or a hold that goes on, a name that can't be used again, or something still hidden or taken
-- down. So does whatever belongs to a case that's still kept, or has an appeal undecided. An action on an account that's
-- gone holds nothing any more.
--
-- Like `clear_audit_log`, it keeps a year whatever it's asked, so someone who takes over the server can't hide what they
-- did.
CREATE FUNCTION clear_actions(keep_days integer) RETURNS bigint
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    here    text := current_setting('hushfire.tenant', true);
    before  timestamptz := now() - make_interval(days => keep_days);
    cleared bigint;
BEGIN
    IF keep_days IS NULL OR keep_days < 365 THEN
        RAISE EXCEPTION 'what moderators did is kept for at least 365 days';
    END IF;
    DELETE FROM moderation_actions AS a
    WHERE a.tenant = here AND a.given_at < before
      AND NOT EXISTS (SELECT FROM reports AS r WHERE r.tenant = here AND r.id = a.report)
      AND NOT EXISTS (
          SELECT FROM appeals AS p WHERE p.tenant = here AND p.action = a.id AND p.outcome IS NULL)
      AND CASE
          WHEN a.lifted_at IS NOT NULL THEN a.lifted_at < before
          WHEN a.ends_at IS NOT NULL THEN a.ends_at < before
          WHEN a.kind IN ('note', 'warning', 'remove-message') THEN true
          WHEN a.kind IN ('remove-voice', 'remove-from-game', 'lock-room') THEN
              NOT EXISTS (SELECT FROM rooms AS r WHERE r.tenant = here AND r.id = a.scope)
          WHEN a.kind IN ('ban', 'protective-hold', 'force-rename') THEN
              a.subject IS NULL AND a.subject_person IS NULL
          WHEN a.kind IN ('hide-listing', 'hide-host', 'hide-setup') THEN
              NOT EXISTS (SELECT FROM listings AS h WHERE h.tenant = here AND h.hidden_by = a.id)
              AND NOT EXISTS (SELECT FROM hosts AS h WHERE h.tenant = here AND h.hidden_by = a.id)
              AND NOT EXISTS (SELECT FROM game_series AS h WHERE h.tenant = here AND h.hidden_by = a.id)
              AND NOT EXISTS (SELECT FROM published_setups AS h WHERE h.tenant = here AND h.hidden_by = a.id)
              AND NOT EXISTS (SELECT FROM listing_templates AS h WHERE h.tenant = here AND h.hidden_by = a.id)
              AND NOT EXISTS (SELECT FROM past_notes AS h WHERE h.tenant = here AND h.hidden_by = a.id)
          -- A photo or a pack that was taken down can't be added again.
          ELSE false
      END;
    GET DIAGNOSTICS cleared = ROW_COUNT;
    RETURN cleared;
END
$$;
REVOKE EXECUTE ON FUNCTION clear_actions(integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION clear_actions(integer) TO hushfire_server;
