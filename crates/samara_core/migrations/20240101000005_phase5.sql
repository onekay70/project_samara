-- =====================================================================
--  FASA 5 :: ANNOUNCEMENTS
-- =====================================================================

CREATE TYPE announcement_type AS ENUM ('INFO', 'WARNING', 'PROMO');

CREATE TABLE announcements (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    title      TEXT        NOT NULL,
    content    TEXT        NOT NULL,
    type       announcement_type NOT NULL DEFAULT 'INFO',
    is_active  BOOLEAN     NOT NULL DEFAULT TRUE,
    created_by UUID        REFERENCES users(id) ON DELETE SET NULL,
    starts_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ends_at    TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_ann_active  ON announcements(is_active) WHERE is_active = TRUE;
CREATE INDEX idx_ann_created ON announcements(created_at DESC);

CREATE TRIGGER trg_ann_updated_at
BEFORE UPDATE ON announcements
FOR EACH ROW EXECUTE FUNCTION set_updated_at();