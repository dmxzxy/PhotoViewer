CREATE TABLE IF NOT EXISTS library_roots (
    id BIGSERIAL PRIMARY KEY,
    path TEXT UNIQUE NOT NULL,
    name TEXT NOT NULL,
    online BOOLEAN NOT NULL DEFAULT TRUE,
    last_scan_at BIGINT NOT NULL DEFAULT 0,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS media (
    id BIGSERIAL PRIMARY KEY,
    root_id BIGINT NOT NULL REFERENCES library_roots(id) ON DELETE RESTRICT,
    path TEXT UNIQUE NOT NULL,
    name TEXT NOT NULL,
    directory TEXT NOT NULL,
    extension TEXT NOT NULL,
    media_type TEXT NOT NULL CHECK (media_type IN ('image', 'video')),
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    width BIGINT,
    height BIGINT,
    modified_at BIGINT NOT NULL,
    favorite BOOLEAN NOT NULL DEFAULT FALSE,
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    indexed_at BIGINT NOT NULL,
    deleted_at BIGINT
);

CREATE INDEX IF NOT EXISTS idx_media_active_modified ON media(modified_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_media_active_name ON media(lower(name)) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_media_root ON media(root_id) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_media_type ON media(media_type) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_media_favorite ON media(favorite) WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS audit_events (
    id BIGSERIAL PRIMARY KEY,
    actor_id TEXT NOT NULL,
    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id BIGINT,
    before_state JSONB,
    after_state JSONB,
    request_id TEXT,
    created_at BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_entity ON audit_events(entity_type, entity_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_actor ON audit_events(actor_id, created_at DESC);
