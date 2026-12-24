-- Simul8:Payments schema - the enterprise payments provider
-- (design reference: design/sentin8-simul8-simulators-design.md 2.1 COMM-4,
-- COMM-10, this file is the SQL truth for it).
--
-- Schema `payments`, database `simul8`, role `simul8_payments_service`
-- (bypass_rls: false). Every tenant table carries ENABLE + FORCE ROW LEVEL
-- SECURITY with the platform tenant predicate.

CREATE SCHEMA IF NOT EXISTS payments;

CREATE TABLE IF NOT EXISTS payments.simulators (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    family          text NOT NULL DEFAULT 'payments',
    simulator       text NOT NULL,
    enabled         boolean NOT NULL DEFAULT false,
    active_scenario text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (env_id, simulator)
);

CREATE TABLE IF NOT EXISTS payments.scenarios (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    family          text NOT NULL DEFAULT 'payments',
    simulator       text NOT NULL,
    name            text NOT NULL,
    description     text NOT NULL DEFAULT '',
    script          jsonb NOT NULL DEFAULT '{}',
    active          boolean NOT NULL DEFAULT false,
    activated_at    timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (env_id, simulator, name)
);

CREATE TABLE IF NOT EXISTS payments.runs (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    simulator       text NOT NULL,
    scenario        text,
    request         jsonb NOT NULL DEFAULT '{}',
    response        jsonb NOT NULL DEFAULT '{}',
    outcome         text NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_payments_runs_env_created
    ON payments.runs (env_id, created_at DESC);

CREATE TABLE IF NOT EXISTS payments.seeds (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    kind            text NOT NULL,
    row             jsonb NOT NULL DEFAULT '{}',
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_payments_seeds_env_kind
    ON payments.seeds (env_id, kind);

CREATE TABLE IF NOT EXISTS payments.outbox (
    id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id              uuid NOT NULL,
    event_type          text NOT NULL,
    stream_family       text NOT NULL,
    payload             jsonb NOT NULL,
    publisher_id_token  text,
    publisher_subject   text,
    relayed             boolean NOT NULL DEFAULT false,
    relayed_at          timestamptz,
    relay_attempts      int NOT NULL DEFAULT 0,
    next_retry_at       timestamptz,
    created_at          timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_payments_outbox_unrelayed
    ON payments.outbox (created_at) WHERE relayed = false;

CREATE TABLE IF NOT EXISTS payments.audit_journal (
    id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id               uuid NOT NULL,
    action               text NOT NULL,
    target_resource_type text,
    target_resource_id   text,
    actor_user_id        text,
    actor_subject_type   text,
    severity             text NOT NULL DEFAULT 'info',
    correlation_id       text,
    before_state         jsonb,
    after_state          jsonb,
    details              jsonb,
    pushed               boolean NOT NULL DEFAULT false,
    pushed_at            timestamptz,
    created_at           timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_payments_audit_journal_unpushed
    ON payments.audit_journal (created_at) WHERE pushed = false;

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['simulators', 'scenarios', 'runs', 'seeds'] LOOP
        EXECUTE format('ALTER TABLE payments.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE payments.%I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format('DROP POLICY IF EXISTS %I_dml ON payments.%I', t, t);
        EXECUTE format(
            'CREATE POLICY %I_dml ON payments.%I '
            'USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id()) '
            'WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id())',
            t, t);
    END LOOP;
END $$;

ALTER TABLE payments.outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE payments.outbox FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS outbox_select ON payments.outbox;
CREATE POLICY outbox_select ON payments.outbox FOR SELECT
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS outbox_insert ON payments.outbox;
CREATE POLICY outbox_insert ON payments.outbox FOR INSERT
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS outbox_update ON payments.outbox;
CREATE POLICY outbox_update ON payments.outbox FOR UPDATE
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

ALTER TABLE payments.audit_journal ENABLE ROW LEVEL SECURITY;
ALTER TABLE payments.audit_journal FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS audit_journal_dml ON payments.audit_journal;
CREATE POLICY audit_journal_dml ON payments.audit_journal
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

CREATE OR REPLACE FUNCTION payments.payments_notify_outbox() RETURNS TRIGGER
LANGUAGE plpgsql AS $fn$
BEGIN
    PERFORM pg_notify('payments_outbox_changed', NEW.id::text);
    RETURN NEW;
END;
$fn$;

DROP TRIGGER IF EXISTS payments_outbox_notify ON payments.outbox;
CREATE TRIGGER payments_outbox_notify AFTER INSERT ON payments.outbox
    FOR EACH ROW EXECUTE FUNCTION payments.payments_notify_outbox();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'simul8_payments_service') THEN
        EXECUTE 'ALTER ROLE simul8_payments_service SET search_path = payments, simul8, public';
        EXECUTE 'GRANT USAGE ON SCHEMA payments TO simul8_payments_service';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON '
             || 'payments.simulators, payments.scenarios, payments.runs, payments.seeds, payments.outbox '
             || 'TO simul8_payments_service';
        EXECUTE 'GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA payments TO simul8_payments_service';
        EXECUTE 'GRANT SELECT, INSERT ON payments.audit_journal TO simul8_payments_service';
        EXECUTE 'GRANT UPDATE (pushed, pushed_at) ON payments.audit_journal TO simul8_payments_service';
    END IF;
END $$;
