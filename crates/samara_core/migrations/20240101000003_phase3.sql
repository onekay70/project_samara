-- =====================================================================
--  FASA 3 :: LOGGING, EMAIL & NOTIFICATION FOUNDATION
-- =====================================================================

-- ---------- Mail Logs ----------
CREATE TABLE mail_logs (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    recipient  TEXT        NOT NULL,
    subject    TEXT        NOT NULL,
    body       TEXT,
    status     TEXT        NOT NULL DEFAULT 'PENDING',  -- PENDING | SUCCESS | FAILED
    error      TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    sent_at    TIMESTAMPTZ
);
CREATE INDEX idx_mail_logs_created ON mail_logs(created_at DESC);
CREATE INDEX idx_mail_logs_status  ON mail_logs(status);

-- ---------- Audit Trails ----------
CREATE TABLE audit_trails (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID        REFERENCES users(id) ON DELETE SET NULL,
    user_emel  TEXT,                 -- snapshot emel (kekal walau user dipadam)
    action     TEXT        NOT NULL, -- CREATE | UPDATE | DELETE | LOGIN | LOGIN_FAILED | LOGOUT
    module     TEXT        NOT NULL, -- AUTH | USER | MAIL | SYSTEM
    entity     TEXT,                 -- cth: "users/8a3f..."
    detail     TEXT,
    ip_address TEXT,
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_audit_created ON audit_trails(created_at DESC);
CREATE INDEX idx_audit_user    ON audit_trails(user_id);
CREATE INDEX idx_audit_module  ON audit_trails(module);
CREATE INDEX idx_audit_action  ON audit_trails(action);