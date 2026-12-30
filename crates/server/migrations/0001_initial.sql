-- The complete schema from BLUEPRINT section 10, plus the additions at the end.

CREATE TABLE users (
    id                UUID PRIMARY KEY,
    apple_sub         TEXT NOT NULL UNIQUE,
    apple_refresh_enc BYTEA,              -- encrypted, used only to revoke access
    username          TEXT UNIQUE,
    username_set_at   TIMESTAMPTZ,
    birthdate         DATE,
    adult_confirmed   BOOLEAN NOT NULL DEFAULT FALSE,
    energy            SMALLINT NOT NULL DEFAULT 5 CHECK (energy BETWEEN 0 AND 5),
    energy_updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    trophies          INTEGER NOT NULL DEFAULT 0 CHECK (trophies >= 0),
    coins             INTEGER NOT NULL DEFAULT 0 CHECK (coins >= 0),
    wins              INTEGER NOT NULL DEFAULT 0,
    matches_played    INTEGER NOT NULL DEFAULT 0,
    banned_until      TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A birth date can be set once and never changed afterwards.
CREATE FUNCTION birthdate_is_final() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.birthdate IS NOT NULL AND NEW.birthdate IS DISTINCT FROM OLD.birthdate THEN
        RAISE EXCEPTION 'birthdate_already_set';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER users_birthdate_final BEFORE UPDATE OF birthdate ON users
    FOR EACH ROW EXECUTE FUNCTION birthdate_is_final();

-- Survives account deletion. Holds no readable personal data.
CREATE TABLE restricted_identities (
    identity_hash BYTEA NOT NULL,         -- HMAC-SHA256 of apple_sub
    key_version   SMALLINT NOT NULL,
    reason        TEXT NOT NULL CHECK (reason IN ('banned', 'underage', 'pending_review')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at    TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (identity_hash, key_version)
);

CREATE TABLE apple_revocations (
    id          UUID PRIMARY KEY,
    token_enc   BYTEA NOT NULL,
    attempts    INTEGER NOT NULL DEFAULT 0,
    next_try_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE server_instances (
    id           UUID PRIMARY KEY,
    started_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per login. Its tokens are in refresh_tokens.
CREATE TABLE sessions (
    id            UUID PRIMARY KEY,
    user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at    TIMESTAMPTZ,
    revoke_reason TEXT CHECK (revoke_reason IN ('logout', 'reuse', 'banned'))
);
CREATE INDEX sessions_user_idx ON sessions (user_id) WHERE revoked_at IS NULL;

CREATE TABLE refresh_tokens (
    token_hash   BYTEA PRIMARY KEY,       -- SHA-256 of a long random token
    session_id   UUID NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    issued_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL,
    used_at      TIMESTAMPTZ,
    cancelled_at TIMESTAMPTZ,
    replaced_by  BYTEA REFERENCES refresh_tokens(token_hash) ON DELETE SET NULL
);
-- At most one usable token per session.
CREATE UNIQUE INDEX refresh_tokens_live_idx ON refresh_tokens (session_id)
    WHERE used_at IS NULL AND cancelled_at IS NULL;

CREATE TABLE push_tokens (
    token      TEXT PRIMARY KEY,
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE friend_requests (
    from_user  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    to_user    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (from_user, to_user),
    CHECK (from_user <> to_user)
);

-- One row per friendship. The smaller id is always user_a.
CREATE TABLE friendships (
    user_a     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_b     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_a, user_b),
    CHECK (user_a < user_b)
);

CREATE TABLE blocks (
    blocker    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker, blocked),
    CHECK (blocker <> blocked)
);

CREATE TABLE messages (
    id         UUID PRIMARY KEY,
    sender     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    recipient  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    client_id  UUID NOT NULL,
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 500),
    sent_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at    TIMESTAMPTZ,
    UNIQUE (sender, client_id)
);
CREATE INDEX messages_pair_idx
    ON messages (LEAST(sender, recipient), GREATEST(sender, recipient), sent_at DESC);

CREATE TABLE matches (
    id           UUID PRIMARY KEY,
    instance_id  UUID NOT NULL,           -- the server process running this match
    player_a     UUID REFERENCES users(id) ON DELETE SET NULL,
    player_b     UUID REFERENCES users(id) ON DELETE SET NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('random', 'challenge')),
    game         TEXT NOT NULL,
    seed         BIGINT NOT NULL,
    status       TEXT NOT NULL CHECK (status IN ('active', 'finished', 'aborted')),
    winner       UUID REFERENCES users(id) ON DELETE SET NULL,
    abort_reason TEXT,
    refunded_a   BOOLEAN NOT NULL DEFAULT FALSE,
    refunded_b   BOOLEAN NOT NULL DEFAULT FALSE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at     TIMESTAMPTZ
);

CREATE INDEX matches_active_idx ON matches (instance_id) WHERE status = 'active';

CREATE TABLE match_rounds (
    match_id UUID NOT NULL REFERENCES matches(id) ON DELETE CASCADE,
    round    SMALLINT NOT NULL CHECK (round BETWEEN 1 AND 3),
    score_a  INTEGER NOT NULL,
    score_b  INTEGER NOT NULL,
    winner   CHAR(1) NOT NULL CHECK (winner IN ('a', 'b')),
    PRIMARY KEY (match_id, round)
);

CREATE TABLE reports (
    id         UUID PRIMARY KEY,
    reporter   UUID REFERENCES users(id) ON DELETE SET NULL,
    reported   UUID REFERENCES users(id) ON DELETE SET NULL,
    reported_identity_hash BYTEA NOT NULL, -- still links the report after deletion
    key_version SMALLINT NOT NULL,
    match_id   UUID REFERENCES matches(id) ON DELETE SET NULL,
    reason     TEXT NOT NULL CHECK (reason IN ('nudity', 'harassment', 'underage', 'cheating', 'other')),
    status     TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'actioned', 'dismissed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    handled_at TIMESTAMPTZ
);
CREATE INDEX reports_open_idx ON reports (reported_identity_hash) WHERE status = 'open';

-- Additions to the blueprint schema.

-- The username rules from section 9, enforced here as well.
ALTER TABLE users ADD CONSTRAINT users_username_format
    CHECK (username ~ '^[a-z][a-z0-9._]{2,15}$');

-- Postgres does not index foreign keys by itself. Without these, deleting an
-- account scans whole tables, and so do lookups from the second player's side.
CREATE INDEX friend_requests_to_idx ON friend_requests (to_user);
CREATE INDEX friendships_user_b_idx ON friendships (user_b);
CREATE INDEX blocks_blocked_idx ON blocks (blocked);
CREATE INDEX messages_recipient_idx ON messages (recipient);
CREATE INDEX push_tokens_user_idx ON push_tokens (user_id);
CREATE INDEX refresh_tokens_session_idx ON refresh_tokens (session_id);
CREATE INDEX refresh_tokens_replaced_by_idx ON refresh_tokens (replaced_by);
CREATE INDEX matches_player_a_idx ON matches (player_a, created_at);
CREATE INDEX matches_player_b_idx ON matches (player_b, created_at);
CREATE INDEX matches_winner_idx ON matches (winner);
CREATE INDEX reports_reporter_idx ON reports (reporter, created_at);
CREATE INDEX reports_reported_idx ON reports (reported, created_at);
CREATE INDEX reports_match_idx ON reports (match_id);
