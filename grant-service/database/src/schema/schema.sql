-- One statement per section. Metadata is stored in typed indexed rows;
-- no JSON snapshot or global per-request journal.
CREATE TABLE scope_usage (
    scope TEXT PRIMARY KEY,
    bytes INTEGER NOT NULL DEFAULT 0 CHECK(bytes >= 0),
    objects INTEGER NOT NULL DEFAULT 0 CHECK(objects >= 0)
) STRICT, WITHOUT ROWID;
-- statement
CREATE TABLE grants (
    id TEXT PRIMARY KEY,
    parent TEXT REFERENCES grants(id) ON DELETE CASCADE,
    scope TEXT NOT NULL REFERENCES scope_usage(scope),
    operations INTEGER NOT NULL CHECK(operations BETWEEN 0 AND 127),
    max_bytes INTEGER,
    max_objects INTEGER,
    CHECK((parent IS NULL AND scope = '*' AND operations = 127 AND max_bytes IS NULL AND max_objects IS NULL)
        OR (parent IS NOT NULL AND max_bytes IS NOT NULL AND max_objects IS NOT NULL
            AND max_bytes BETWEEN 1 AND 9007199254740991
            AND max_objects BETWEEN 1 AND 9007199254740991))
) STRICT, WITHOUT ROWID;
-- statement
CREATE UNIQUE INDEX single_root ON grants((1)) WHERE parent IS NULL;
-- statement
CREATE INDEX grant_children ON grants(parent);
-- statement
CREATE TABLE credentials (
    id TEXT PRIMARY KEY,
    grant_id TEXT NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('issuer','user')),
    hash TEXT NOT NULL UNIQUE,
    root_token TEXT,
    CHECK((kind='issuer' AND id=grant_id) OR (kind='user' AND id<>grant_id AND root_token IS NULL))
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX credential_grant ON credentials(grant_id,kind);
-- statement
CREATE TABLE grant_ancestors (
    ancestor TEXT NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
    descendant TEXT NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
    PRIMARY KEY(ancestor,descendant)
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX grant_parents ON grant_ancestors(descendant,ancestor);
-- statement
CREATE TRIGGER grant_insert AFTER INSERT ON grants BEGIN
    INSERT INTO grant_ancestors SELECT ancestor, NEW.id FROM grant_ancestors WHERE descendant=NEW.parent;
    INSERT INTO grant_ancestors VALUES(NEW.id,NEW.id);
END;
-- statement
CREATE TABLE objects (
    key TEXT PRIMARY KEY,
    bytes INTEGER NOT NULL CHECK(bytes BETWEEN 0 AND 10000000000),
    sha256 TEXT NOT NULL CHECK(length(sha256)=64),
    version TEXT NOT NULL UNIQUE CHECK(length(version)=32)
) STRICT, WITHOUT ROWID;
-- statement
-- What is public. The public tree is derived from these rows, and a version
-- file is kept while it is either current or public.
CREATE TABLE publications (
    key TEXT PRIMARY KEY,
    bytes INTEGER NOT NULL CHECK(bytes BETWEEN 0 AND 10000000000),
    sha256 TEXT NOT NULL CHECK(length(sha256)=64),
    version TEXT NOT NULL CHECK(length(version)=32)
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX publication_version ON publications(version);
-- statement
-- Host-local: public links not yet known to match their publication row.
-- A definitively refused publish returns to the prior row. Rows installed
-- by replication are never undone here (revert=0). Each request for the key
-- draws a new attempt number, so that an older one cannot settle it.
CREATE TABLE publication_pending (
    key TEXT PRIMARY KEY,
    revert INTEGER NOT NULL CHECK(revert IN (0,1)),
    prior_bytes INTEGER,
    prior_sha256 TEXT,
    prior_version TEXT,
    attempt INTEGER NOT NULL DEFAULT (random())
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX publication_prior ON publication_pending(prior_version);
-- statement
CREATE TABLE directories (key TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;
-- statement
CREATE TABLE version_sequence (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    namespace TEXT NOT NULL CHECK(length(namespace)=16),
    counter INTEGER NOT NULL CHECK(counter>=0)
) STRICT;
-- statement
INSERT INTO version_sequence VALUES(1,lower(hex(randomblob(8))),0);
-- statement
-- Those this host used in its earlier terms.
CREATE TABLE earlier_namespaces (namespace TEXT PRIMARY KEY) STRICT, WITHOUT ROWID;
-- statement
CREATE TABLE staging_budget (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    max_bytes INTEGER NOT NULL CHECK(max_bytes BETWEEN 1 AND 9007199254740991),
    max_uploads INTEGER NOT NULL CHECK(max_uploads BETWEEN 1 AND 1000000),
    bytes INTEGER NOT NULL CHECK(bytes>=0),
    uploads INTEGER NOT NULL CHECK(uploads>=0)
) STRICT;
-- statement
INSERT INTO staging_budget VALUES(1,20000000000,1024,0,0);
-- statement
CREATE TABLE staged_versions (
    version TEXT PRIMARY KEY CHECK(length(version)=32),
    lease_until INTEGER NOT NULL CHECK(lease_until>=0),
    reserved_bytes INTEGER NOT NULL DEFAULT 0 CHECK(reserved_bytes BETWEEN 0 AND 10000000000)
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX stage_expiration ON staged_versions(lease_until,version);
-- statement
CREATE TABLE retired_versions (
    version TEXT PRIMARY KEY CHECK(length(version)=32),
    staging_bytes INTEGER CHECK(staging_bytes BETWEEN 0 AND 10000000000),
    -- The change sequence around retirement. Trigger order is undefined, so it
    -- may or may not count the retiring change: only a later checkpoint is sure
    -- not to name this version.
    sequence INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX retired_order ON retired_versions(sequence);
-- statement
CREATE TRIGGER stage_insert AFTER INSERT ON staged_versions BEGIN
    UPDATE staging_budget SET uploads=uploads+1,bytes=bytes+NEW.reserved_bytes WHERE singleton=1;
END;
-- statement
CREATE TRIGGER stage_update AFTER UPDATE OF reserved_bytes ON staged_versions BEGIN
    UPDATE staging_budget SET bytes=bytes+NEW.reserved_bytes-OLD.reserved_bytes WHERE singleton=1;
END;
-- statement
CREATE TRIGGER stage_delete AFTER DELETE ON staged_versions BEGIN
    UPDATE staging_budget SET uploads=uploads-1,bytes=bytes-OLD.reserved_bytes WHERE singleton=1;
END;
-- statement
CREATE TRIGGER retired_stage_insert AFTER INSERT ON retired_versions WHEN NEW.staging_bytes IS NOT NULL BEGIN
    UPDATE staging_budget SET uploads=uploads+1,bytes=bytes+NEW.staging_bytes WHERE singleton=1;
END;
-- statement
CREATE TRIGGER retired_stage_delete AFTER DELETE ON retired_versions WHEN OLD.staging_bytes IS NOT NULL BEGIN
    UPDATE staging_budget SET uploads=uploads-1,bytes=bytes-OLD.staging_bytes WHERE singleton=1;
END;
-- statement
CREATE TRIGGER object_insert AFTER INSERT ON objects BEGIN
    UPDATE scope_usage SET bytes=bytes+NEW.bytes+512, objects=objects+1 WHERE scope IN (
        WITH RECURSIVE prefix(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM prefix WHERE n<length(NEW.key))
        SELECT substr(NEW.key,1,n)||'*' FROM prefix UNION SELECT '*' UNION SELECT NEW.key
    );
END;
-- statement
CREATE TRIGGER object_update AFTER UPDATE ON objects BEGIN
    SELECT CASE WHEN NEW.key<>OLD.key OR NEW.version=OLD.version THEN RAISE(ABORT,'immutable identity') END;
    UPDATE scope_usage SET bytes=bytes+NEW.bytes-OLD.bytes WHERE scope IN (
        WITH RECURSIVE prefix(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM prefix WHERE n<length(NEW.key))
        SELECT substr(NEW.key,1,n)||'*' FROM prefix UNION SELECT '*' UNION SELECT NEW.key
    );
    INSERT INTO retired_versions(version,sequence) SELECT OLD.version,(SELECT sequence FROM replication_state)
        WHERE NOT EXISTS(SELECT 1 FROM publications WHERE version=OLD.version)
        AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=OLD.version);
END;
-- statement
CREATE TRIGGER object_delete AFTER DELETE ON objects BEGIN
    UPDATE scope_usage SET bytes=bytes-OLD.bytes-512, objects=objects-1 WHERE scope IN (
        WITH RECURSIVE prefix(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM prefix WHERE n<length(OLD.key))
        SELECT substr(OLD.key,1,n)||'*' FROM prefix UNION SELECT '*' UNION SELECT OLD.key
    );
    INSERT INTO retired_versions(version,sequence) SELECT OLD.version,(SELECT sequence FROM replication_state)
        WHERE NOT EXISTS(SELECT 1 FROM publications WHERE version=OLD.version)
        AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=OLD.version);
END;
-- statement
CREATE TABLE subscriptions (
    id TEXT PRIMARY KEY,
    grant_id TEXT NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
    scope TEXT NOT NULL,
    events INTEGER NOT NULL CHECK(events BETWEEN 1 AND 7),
    endpoint TEXT NOT NULL,
    p256dh TEXT NOT NULL,
    auth TEXT NOT NULL,
    cap_hash TEXT NOT NULL,
    UNIQUE(endpoint,scope,events)
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX subscription_grant ON subscriptions(grant_id);
-- statement
CREATE INDEX subscription_scope ON subscriptions(scope);
-- statement
CREATE TABLE outbox (
    subscription TEXT PRIMARY KEY REFERENCES subscriptions(id) ON DELETE CASCADE,
    generation INTEGER NOT NULL CHECK(generation>0),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK(attempts>=0),
    next_at INTEGER NOT NULL DEFAULT 0 CHECK(next_at>=0)
) STRICT, WITHOUT ROWID;
-- statement
CREATE INDEX outbox_due ON outbox(next_at,subscription);
-- statement
CREATE TABLE push_config (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    generation INTEGER NOT NULL CHECK(generation>=0),
    max_subscriptions INTEGER NOT NULL CHECK(max_subscriptions>=0),
    max_outbox INTEGER NOT NULL CHECK(max_outbox>=0),
    vapid_private TEXT,
    vapid_public TEXT
) STRICT;
-- statement
INSERT INTO push_config VALUES(1,0,2000,10000,NULL,NULL);
-- statement
CREATE VIEW grant_usage AS
SELECT g.id,
    s.bytes
    + 2048*(SELECT count(*) FROM grant_ancestors a WHERE a.ancestor=g.id)
    + 128*(SELECT coalesce(sum(max(0,(SELECT count(*) FROM credentials c WHERE c.grant_id=a.descendant AND c.kind='user')-1)),0)
           FROM grant_ancestors a WHERE a.ancestor=g.id)
    + 4096*(SELECT count(*) FROM grant_ancestors a JOIN subscriptions p ON p.grant_id=a.descendant WHERE a.ancestor=g.id)
      AS bytes,
    s.objects
    + (SELECT count(*) FROM grant_ancestors a JOIN subscriptions p ON p.grant_id=a.descendant WHERE a.ancestor=g.id)
      AS objects
FROM grants g JOIN scope_usage s ON s.scope=g.scope;
-- statement
-- Host-local position and size of the change log; see tracking/. Rows
-- counts replicated rows; it starts at one for push_config.
CREATE TABLE replication_state (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    sequence INTEGER NOT NULL CHECK(sequence>=0),
    pruned INTEGER NOT NULL CHECK(pruned>=0),
    changed INTEGER NOT NULL,
    rows INTEGER NOT NULL
) STRICT;
-- statement
INSERT INTO replication_state VALUES(1,0,0,0,1);
-- statement
-- One record per changed replicated row, including deleted rows.
CREATE TABLE change_log (
    tbl TEXT NOT NULL,
    key TEXT NOT NULL,
    sequence INTEGER NOT NULL,
    PRIMARY KEY(tbl,key)
) STRICT, WITHOUT ROWID;
-- statement
CREATE UNIQUE INDEX change_order ON change_log(sequence);
-- statement
CREATE TRIGGER change_insert AFTER INSERT ON change_log BEGIN
    UPDATE replication_state SET changed=changed+1 WHERE singleton=1;
END;
-- statement
CREATE TRIGGER change_delete AFTER DELETE ON change_log BEGIN
    UPDATE replication_state SET changed=changed-1 WHERE singleton=1;
END;
-- statement
-- Host-local role. A term is one period of leadership: the time it began in
-- the high bits, and 20 random low bits so that no two terms are the same.
-- Cleared is the operator's permission to serve without asking other hosts.
-- Serving is only true of a running provider; each start resets it. A
-- replica held everything its leader had at complete_at.
CREATE TABLE replication_host (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    role TEXT NOT NULL CHECK(role IN ('leader','replica')),
    term INTEGER NOT NULL CHECK(term>=0),
    cleared INTEGER NOT NULL DEFAULT 0 CHECK(cleared IN (0,1)),
    serving INTEGER NOT NULL DEFAULT 0 CHECK(serving IN (0,1)),
    handover TEXT,
    complete_at INTEGER
) STRICT;
-- statement
INSERT INTO replication_host(singleton,role,term)
    VALUES(1,'leader',(CAST(strftime('%s','now') AS INTEGER)<<20)|(random()&1048575));
-- statement
-- The sequence at which each term began.
CREATE TABLE replication_terms (
    term INTEGER PRIMARY KEY,
    start INTEGER NOT NULL CHECK(start>=0)
) STRICT;
-- statement
INSERT INTO replication_terms SELECT term,0 FROM replication_host;
-- statement
-- What this host last heard from each other host. Retained is the position
-- the change log is kept for; NULL means that host needs a full pass. Asked_at
-- is when that host last reached this one, seen_at when it last answered.
CREATE TABLE replication_peers (
    name TEXT PRIMARY KEY,
    role TEXT,
    term INTEGER,
    sequence INTEGER,
    seen_at INTEGER,
    asked_at INTEGER,
    retained INTEGER
) STRICT, WITHOUT ROWID;
-- statement
-- The rows of a full copy, only while it is installed.
CREATE TABLE replication_seen (
    tbl TEXT NOT NULL,
    key TEXT NOT NULL,
    PRIMARY KEY(tbl,key)
) STRICT, WITHOUT ROWID;
-- statement
-- Fetched version files that no installed row names yet. The digest is set
-- once the complete file is known to be on disk under its name.
CREATE TABLE replication_files (
    version TEXT PRIMARY KEY CHECK(length(version)=32),
    sha256 TEXT
) STRICT, WITHOUT ROWID;
