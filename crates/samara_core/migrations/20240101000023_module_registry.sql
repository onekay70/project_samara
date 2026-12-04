-- Module Registry: skema medan bagi modul dijana (JSON scaffolder).
-- Jadual data sebenar (mod_<kod>) dijana melalui migrasi app / CLI.

CREATE TABLE IF NOT EXISTS module_registry (
    kod         TEXT PRIMARY KEY REFERENCES app_modules(kod) ON DELETE CASCADE,
    fields      JSONB NOT NULL DEFAULT '[]'::jsonb,
    table_name  TEXT NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT module_registry_table_name_chk
        CHECK (table_name = 'mod_' || kod)
);

CREATE INDEX IF NOT EXISTS idx_module_registry_updated
    ON module_registry (updated_at DESC);
