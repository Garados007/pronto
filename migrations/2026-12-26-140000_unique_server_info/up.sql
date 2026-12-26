-- Concurrent updates could leave multiple infos for a single server. Keep only the newest one.
CREATE TEMP TABLE "stale_info" ON COMMIT DROP AS
SELECT id FROM (
    SELECT id, row_number() OVER (
        PARTITION BY "server_id" ORDER BY created_at DESC, id
    ) AS n
    FROM "server_info"
) AS ranked
WHERE n > 1;

DELETE FROM "server_game" WHERE "game_info_id" IN (SELECT id FROM "stale_info");
DELETE FROM "server_info" WHERE id IN (SELECT id FROM "stale_info");

ALTER TABLE "server_info"
    ADD CONSTRAINT "server_info_server_id_key" UNIQUE ("server_id");
