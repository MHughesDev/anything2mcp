-- owner: a2m-actions
-- The autonomy grants a person made, and the writes that ran without a
-- person under one (spec section 227, decision 0505). Written by
-- `a2m-actions` alone: a grant only by the person's own act carried out on
-- the engine's page (`autonomy.grant`), a revocation by `autonomy.revoke`,
-- and a write's row by the write gate in the transaction that begins the
-- writes. Read by the write gate, by the publish path, and by
-- `autonomy.status`. A grant from the installation's `autonomy.toml` is
-- never stored here: it is read from that file at each start. Moments are
-- milliseconds since 1970, from the store's clock.

-- One grant. `scope_kind` is a scope kind of section 227 and `scope_name`
-- the name it is for, empty for `default`. `record_filter` is kept as
-- written; record filters are not built, so the grant flow refuses one
-- before it is stored. `expires_at` is null only for a grant that does not
-- raise the level (`read-only`, `dry-run`, `ask`). A grant is never
-- deleted: a revoked one keeps who revoked it and when, and from then on
-- counts for nothing. `source` is `presence`: the person's press and
-- presence prompt.
CREATE TABLE actions_autonomy_grants (
    grant_id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    level TEXT NOT NULL
        CHECK (level IN ('read-only', 'ask', 'trusted', 'full', 'dry-run')),
    scope_kind TEXT NOT NULL CHECK (scope_kind IN (
        'default', 'project', 'target', 'environment', 'toolset', 'operation',
        'caller_connection')),
    scope_name TEXT NOT NULL,
    record_filter TEXT,
    expires_at INTEGER,
    granted_by TEXT NOT NULL,
    granted_at INTEGER NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('presence')),
    preset TEXT,
    revoked_at INTEGER,
    revoked_by TEXT,
    CHECK (level IN ('read-only', 'ask', 'dry-run') OR expires_at IS NOT NULL),
    CHECK (expires_at IS NULL OR expires_at > granted_at)
) STRICT;

CREATE INDEX actions_autonomy_grants_by_workspace
    ON actions_autonomy_grants (workspace_id, revoked_at);

-- One write that ran without a person because of the level a grant set:
-- what the limits of section 227, group 3, count. `run_id` is the run whose
-- writes began, `cleared_at` when, and `records` how many records the run
-- planned. Never a value.
CREATE TABLE actions_autonomy_writes (
    run_id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    cleared_at INTEGER NOT NULL,
    records INTEGER NOT NULL
) STRICT;

CREATE INDEX actions_autonomy_writes_by_time
    ON actions_autonomy_writes (workspace_id, cleared_at);
