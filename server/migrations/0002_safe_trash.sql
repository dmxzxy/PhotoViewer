ALTER TABLE media ADD COLUMN IF NOT EXISTS trashed_at BIGINT;
ALTER TABLE media ADD COLUMN IF NOT EXISTS trashed_by TEXT;

CREATE INDEX IF NOT EXISTS idx_media_visible_modified
    ON media(modified_at DESC)
    WHERE deleted_at IS NULL AND trashed_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_media_trash
    ON media(trashed_at DESC)
    WHERE trashed_at IS NOT NULL;
