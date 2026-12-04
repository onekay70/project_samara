-- Fasa O: pautan subjek OpenID Connect
ALTER TABLE users ADD COLUMN IF NOT EXISTS oidc_sub TEXT;
CREATE UNIQUE INDEX IF NOT EXISTS uq_users_oidc_sub ON users (oidc_sub)
  WHERE oidc_sub IS NOT NULL;
