-- Integrasi app-ke-app: klien API key + langganan webhook.
-- Prinsip: jangan kongsi DB; komunikasi melalui HTTP + kunci + event.

CREATE TABLE IF NOT EXISTS integration_clients (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kod          TEXT NOT NULL UNIQUE
                 CHECK (kod ~ '^[A-Z][A-Z0-9_]{1,31}$'),
    nama         TEXT NOT NULL,
    api_key_hash TEXT NOT NULL,
    api_key_hint TEXT NOT NULL DEFAULT '',
    skop         TEXT[] NOT NULL DEFAULT '{}',
    is_enabled   BOOLEAN NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS integration_webhooks (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    client_id   UUID NOT NULL REFERENCES integration_clients(id) ON DELETE CASCADE,
    url         TEXT NOT NULL,
    events      TEXT[] NOT NULL DEFAULT '{}',
    secret      TEXT,
    is_enabled  BOOLEAN NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_integration_webhooks_client
    ON integration_webhooks (client_id);

CREATE TABLE IF NOT EXISTS integration_webhook_deliveries (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    webhook_id   UUID REFERENCES integration_webhooks(id) ON DELETE SET NULL,
    client_id    UUID REFERENCES integration_clients(id) ON DELETE SET NULL,
    event        TEXT NOT NULL,
    payload      JSONB NOT NULL,
    status_code  INT,
    ok           BOOLEAN NOT NULL DEFAULT FALSE,
    error        TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_integration_deliveries_created
    ON integration_webhook_deliveries (created_at DESC);
