-- Fasa E: config JSONB (workflow, dsb.) pada module_registry.

ALTER TABLE module_registry
    ADD COLUMN IF NOT EXISTS config JSONB NOT NULL DEFAULT '{}'::jsonb;
