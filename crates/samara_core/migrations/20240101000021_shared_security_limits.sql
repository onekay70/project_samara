CREATE TABLE request_rate_limits (
    namespace   TEXT        NOT NULL,
    key_hash    TEXT        NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_request_rate_limits_key_time
    ON request_rate_limits (namespace, key_hash, occurred_at);
CREATE INDEX idx_request_rate_limits_expiry
    ON request_rate_limits (occurred_at);

CREATE TABLE captcha_used_nonces (
    nonce      TEXT        PRIMARY KEY,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_captcha_used_nonces_expiry
    ON captcha_used_nonces (expires_at);
