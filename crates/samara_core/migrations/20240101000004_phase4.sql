-- =====================================================================
--  FASA 4 :: GENERATED PASSWORD, CAPTCHA, FIRST-LOGIN, VISITOR COUNTER
-- =====================================================================

-- 1. Flag paksa tukar kata laluan (akaun baharu / reset)
ALTER TABLE users
    ADD COLUMN require_password_change BOOLEAN NOT NULL DEFAULT FALSE;

-- 2. Visitor counter — jejak sesi pelawat
CREATE TABLE visitor_counters (
    id           UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    session_key  TEXT        NOT NULL UNIQUE,     -- UUID cookie-based
    ip_address   TEXT,
    user_agent   TEXT,
    first_seen   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_visitor_last_seen ON visitor_counters(last_seen DESC);
CREATE INDEX idx_visitor_first     ON visitor_counters(first_seen DESC);

-- Fungsi pembersihan rekod lama (> 30 hari) — boleh dipanggil cron nanti
CREATE OR REPLACE FUNCTION prune_old_visitors() RETURNS void AS $$
BEGIN
    DELETE FROM visitor_counters WHERE last_seen < NOW() - INTERVAL '30 days';
END;
$$ LANGUAGE plpgsql;