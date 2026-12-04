-- Dual-control: permintaan tindakan merosakkan (purge / lupus) perlu Super kedua.
CREATE TABLE IF NOT EXISTS dual_control_actions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    action_kod      TEXT NOT NULL,
    payload         JSONB NOT NULL DEFAULT '{}',
    requested_by    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    requested_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at      TIMESTAMPTZ NOT NULL,
    status          TEXT NOT NULL DEFAULT 'PENDING'
                    CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'EXPIRED', 'EXECUTED', 'FAILED')),
    approved_by     UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at     TIMESTAMPTZ,
    note            TEXT,
    result          JSONB
);

CREATE INDEX IF NOT EXISTS idx_dual_control_status
    ON dual_control_actions (status, requested_at DESC);

CREATE INDEX IF NOT EXISTS idx_dual_control_action
    ON dual_control_actions (action_kod, status);
