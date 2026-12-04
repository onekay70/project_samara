-- Fasa I: polisi penahanan audit/mail automatik.

CREATE TABLE IF NOT EXISTS system_retention (
    id           SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    enabled      BOOLEAN NOT NULL DEFAULT FALSE,
    audit_days   INT NOT NULL DEFAULT 365 CHECK (audit_days >= 30),
    mail_days    INT NOT NULL DEFAULT 365 CHECK (mail_days >= 30),
    last_run_at  TIMESTAMPTZ,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO system_retention (id) VALUES (1)
ON CONFLICT (id) DO NOTHING;
