# FaceOff: project blueprint

This is the source of truth for building FaceOff. Read all of it before writing code.
Build it one milestone at a time (section 13) and stop at every gate marked **STOP**.

Contents: 1 Product · 2 Scope · 3 Stack · 4 Repository · 5 Architecture · 6 Game rules · 7 Match lifecycle · 8 Real-time protocol · 9 REST API · 10 Database · 11 Safety and privacy · 12 iOS app · 13 Milestones · 14 Testing · 15 Open decisions

---

## 1. Product

FaceOff is a live 1v1 iPhone game. Two players see each other on a 50/50 split screen: opponent on top, you on the bottom. Each plays an AR face-filter game by moving their own face. The game is picked at random, and a match is best of three rounds.

**It is a game, not a video chat app.** That affects App Store approval, so protect it in every decision:

- Video exists only during a match. It starts after both players accept and ends when the match ends.
- There is no way to stay on camera with someone after a match.
- Text chat exists only between added friends.

### Words used in this document

| Word | Meaning |
|---|---|
| Match | One best-of-3 contest between two players |
| Round | One 20-second play of the chosen game |
| Offer | The Accept or Skip step before a random match |
| Challenge | An invite to a private match with a friend |
| Tile | One half of the split screen |
| Seed | The random number that makes both players' falling items identical |

---

## 2. Scope

### In version 1

1. Sign in with Apple, 18+ check, unique username
2. Lobby: Find Match, Challenge a Friend, mystery game pool (preview only, not tappable)
3. Random matching with Accept or Skip, behind a server switch
4. Private matches with friends
5. Roulette that always lands on **Nose Catch**
6. Nose Catch, best of three
7. Energy: maximum 5, each match costs 1, recharges over time
8. Friends: exact username search, requests, private messages
9. Profile: username, win rate, wins, matches played, trophies, coins
10. Report and block, on the accept, match, results and chat screens, as designed

### Not in version 1

- Android, iPad layout, web
- Other playable games. Blink Jump, Tilt Run and Tap Rush appear in the pool as names only
- **Microphone audio.** Players see each other but do not hear each other. The game may play its own sounds
- Group matches, spectators, match recording, calls outside matches
- Leaderboards, seasons, a shop

Do not build these or add hooks for them. The one exception: `game-core` must allow a second game to be added later (section 6.7).

### Rules that must always hold

- Other players see a **username** only. Never expose a real name, email, Apple ID or internal database ID in the interface.
- Players **cannot choose** the game.
- **The server decides** scores, energy, coins, trophies and results. The app never reports its own score.
- Blocked players never meet: no match, challenge, request, message or search result, in either direction.

---

## 3. Stack

| Area | Choice |
|---|---|
| iOS app | Swift, SwiftUI, iOS 17 or later, iPhone only, portrait only |
| Falling items | SpriteKit, drawn over the video |
| Face tracking | ARKit (`ARFaceTrackingConfiguration`) |
| Video | LiveKit: Swift SDK in the app, `livekit-api` crate on the server |
| Shared rules | Rust crate `game-core`, exposed to Swift with UniFFI |
| Server | Rust, Tokio, Axum (HTTP and WebSocket) |
| Database | PostgreSQL through SQLx, with migrations in the repo |
| Short-lived data | Redis: queue, presence, rate limits |
| Push | APNs |
| Local development | Docker Compose: Postgres, Redis, LiveKit in dev mode |

Notes:

- Check each library's current documentation and use its latest stable version. Pin versions in lock files. Do not rely on remembered APIs, above all for LiveKit, UniFFI and ARKit.
- Run **one server program** with separate modules. Do not split it into microservices.
- Ask before adding any large dependency that is not listed here.

---

## 4. Repository

```
faceoff/
  CLAUDE.md                 working rules for Claude Code
  BLUEPRINT.md              this file
  Cargo.toml                Rust workspace
  docker-compose.yml
  .env.example              names only, never real secrets
  design/
    screens/                one PNG per screen
  crates/
    game-core/              pure game rules, no I/O
    game-core-ffi/          UniFFI wrapper for Swift
    server/
      migrations/
      src/
        main.rs  config.rs  error.rs  state.rs
        auth/  users/  energy/  friends/  messages/
        matchmaking/  matches/  safety/  realtime/  push/
        video/              LiveKit rooms and tokens
      tests/
  protocol/
    fixtures/               example JSON messages, tested by both sides
  ios/
    FaceOff/
      App/  Design/  Core/  Networking/  Camera/  Match/
      Features/  Onboarding/ Lobby/ Friends/ Chat/ Profile/ Safety/
    FaceOffTests/
  scripts/
    build-ios-core.sh       builds the XCFramework from game-core-ffi
```

---

## 5. Architecture

```
iPhone app (Swift)
  Screens ----------- HTTPS ---------> API            \
  Match view -------- WebSocket -----> Match server    > one Rust program --> Postgres
  ARKit camera ------ WebRTC --------> LiveKit         /                  --> Redis
                                          ^------------ rooms and tokens
  game-core (Rust, via UniFFI)  <== same code ==>  game-core (Rust)
```

- **Video never passes through our server.** Each phone publishes to a private LiveKit room holding exactly two participants.
- **Face tracking runs on the phone.** Only nose positions are sent, never face geometry.
- **Each active match is one Tokio task** that owns its state in memory. Other code talks to it over channels. Finished results go to Postgres.
- **Version 1 runs as a single server instance.** Section 7.7 covers crashes and updates.

---

## 6. Game rules: `game-core`

This crate is pure. It has no network, clock, files, logging or global state. The same inputs must give the same result on every device.

### 6.1 Exact arithmetic

- **No floating point anywhere in this crate.** Use `i32` units, where **100 units = 1 point**.
- Time is counted in **ticks: 60 per second**.
- Implement a small documented generator (PCG32) inside the crate, so a dependency update can never change results.
- Round seed = a fixed mix of match seed and round number. Cover it with a test.

### 6.2 Playing field

The field is always 390 × 420 points (39,000 × 42,000 units), whatever the phone size. The app scales it to the tile. Origin is top left, and x is in **mirrored** (selfie) coordinates for both players.

| Value | Points | Units |
|---|---|---|
| Nose x, allowed range | 60 to 330 | 6,000 to 33,000 |
| Nose y, allowed range | 150 to 330 | 15,000 to 33,000 |
| Basket rim | nose y + 10 | + 1,000 |
| Catch distance from basket centre | 56 each side | 5,600 |
| Item start x | 45 to 345 | 4,500 to 34,500 |
| Item start y | −30 | −3,000 |
| Item removed at y | 450 | 45,000 |

### 6.3 Items

| Item | Chance | Points |
|---|---|---|
| Coin | 54% | +1 |
| Star | 18% | +3 |
| Bomb | 28% | −2 |

A score never goes below 0.

### 6.4 Difficulty

| Round | Fall speed (units per tick) | Ticks between items |
|---|---|---|
| 1 | 308 | 47 |
| 2 | 392 | 38 |
| 3 | 483 | 31 |

The first item appears at tick 12. A round lasts 1,200 ticks (20 seconds), after a 3-second countdown that is not simulated.

### 6.5 Catching

Items fall identically for both players, but each player catches from their own copy. On every tick, for each item a player has not caught:

1. `rel = item.y − rim.y`
2. If `rel` was below 0 on the previous tick, is now 0 or more, and `|item.x − nose.x|` is at most 5,600, the item is caught.

If the face is not visible on that tick, nothing can be caught.

### 6.6 Winning

- The higher score wins the round. First to two rounds wins the match.
- **Tie at tick 1,200:** play continues until the scores differ, for at most 900 extra ticks.
- **Still tied:** whoever caught fewer bombs wins the round. If that is equal too, decide with the round's generator.

### 6.7 Suggested interface

```rust
pub struct NoseSample { pub x: i32, pub y: i32, pub face_visible: bool }
pub enum ItemKind { Coin, Star, Bomb }
pub enum GameId { NoseCatch }

pub struct RoundSim { /* private */ }

impl RoundSim {
    pub fn new(game: GameId, match_seed: u64, round: u8) -> Self;
    /// Advances one tick. Samples are clamped to the allowed range here.
    pub fn step(&mut self, a: NoseSample, b: NoseSample) -> Vec<GameEvent>;
    pub fn snapshot(&self) -> RoundSnapshot;      // items per player, scores, tick
    pub fn outcome(&self) -> Option<RoundOutcome>; // None while still playing
}
```

The FFI wrapper may add coarser calls so that Swift does not cross the boundary many times per frame.

---

## 7. Match lifecycle

### 7.1 States

```
Random:     SEARCHING -> OFFERED ----\
Challenge:  INVITED ------------------+-> STARTING -> ROULETTE -> COUNTDOWN -> ROUND -> ROUND_RESULT
                                                                      ^                     |
                                                                      +---- next round -----+
                                                                                            |
                                                                                            v
                                                              FINISHED  (ABORTED is reachable from any state)
```

### 7.2 Timings (server configuration, not hard-coded)

| Step | Time limit | If it runs out |
|---|---|---|
| Offer | 10 s | Counts as Skip |
| Challenge invite | 30 s | Invite expires |
| STARTING: both phones report ready | 15 s | Abort and refund |
| Roulette | 4 s | Continues |
| Countdown | 3 s | Continues |
| Round result | 2.5 s | Continues |
| Reconnect during a match | 8 s | That player forfeits |

### 7.3 Accept or Skip

- The offer shows only the opponent's username and avatar. **No video token exists yet.**
- Create the LiveKit room and tokens **only after both players accept**. This must be enforced on the server. Section 7.8 has the exact rules.
- Skip costs nothing and returns the player to the queue. Do not offer the same pair again for 10 minutes.
- Never tell a player that the other one skipped. Show the search screen again.
- Friend challenges skip this step, because joining the invite is the acceptance.

### 7.4 Energy

- Both players pay 1 energy when a match enters STARTING, in the same database transaction that creates the match. If either has 0, neither pays and no match is created.
- **Always lock both players in the same order**, or two transactions can deadlock:

```sql
SELECT id, energy, energy_updated_at FROM users
WHERE id IN ($1, $2) ORDER BY id ASC FOR UPDATE;
```

- Use one shared function for this. Refunds and rewards must use it too.
- **Refund both** if the match aborts before round 1 begins, or if the server fails at any point.
- **No refund** for quitting or disconnecting after round 1 begins.
- **If a match is ended by a report, block or ban** after round 1 begins, the player who was reported, blocked or banned gets no refund. The other player does, within the daily limit in section 15.
- Record refunds separately for each player (`refunded_a`, `refunded_b`), so none is ever paid twice.
- Recharge is calculated, not scheduled. Store `energy` and `energy_updated_at`:

```
gained  = floor((now - energy_updated_at) / 20 minutes)
current = min(5, energy + gained)
```

When spending, move `energy_updated_at` forward by `gained × 20 minutes`, so partial progress is kept. If `current` had reached 5, set it to `now` instead. Lock the row while doing this. A refund adds 1 but never goes above 5.

### 7.5 Rewards

| Result | Trophies | Coins |
|---|---|---|
| Win | +25 | +10 |
| Loss | −10, never below 0 | +2 |

Write the result, rewards and statistics in **one transaction**, safe to run twice. Start it with `UPDATE matches SET status = 'finished' … WHERE id = $1 AND status = 'active'`, and stop if no row changed. An aborted match changes no statistics. A forfeit counts as a loss for the player who left and a win for the other.

### 7.6 How the server scores

1. The server sends the seed and the start time of each round.
2. Each app records one nose sample per tick and sends them in batches of 4, about 15 messages a second.
3. The server feeds the samples to `game-core` and broadcasts the scores.
4. The app runs the same simulation for instant feedback, but **always shows the server's score when they differ**.
5. For missing samples, the server repeats the last one for up to 30 ticks. After that it treats the face as not visible.
6. After a round's final tick, the server waits up to 500 ms for late samples, then closes the round.

Reject batches that are out of order or more than 15 ticks ahead of server time. Log movement that is impossibly fast. Do not punish it automatically in version 1.

### 7.7 Crashes and updates

A crash gives the server no chance to clean up, so recovery must not depend on shutdown code.

- Each server process creates an `instance_id` at start and updates its row in `server_instances` every 5 seconds. Every match stores the `instance_id` that runs it.
- **Recovery sweep:** at start, and every 30 seconds after that, find matches that are still `active` and whose instance has not been seen for 30 seconds. For each one, in a single transaction: set it to `aborted` with reason `server_restart`, and refund both players.
- **Never abort a match only because this process did not start it.** During an update, the old process may still be running live matches.
- Both the sweep and a normal finish use `WHERE status = 'active'`, so whichever comes first wins and the other does nothing.
- **Normal shutdown (SIGTERM):** stop taking new matches, close connections that are not in a match so that they reconnect to the new process, let running matches finish for up to 5 minutes, then abort and refund the rest.
- The sweep also deletes any LiveKit room that has no active match.

### 7.8 Video rooms

**Create the room** from the server, before issuing tokens:

- Name: exactly the match ID
- `max_participants: 2`. This is a setting on the room. It is not a token permission
- Short `empty_timeout` and `departure_timeout`, longer than the 8-second reconnect limit

**Issue one token to each player:**

| Setting | Value |
|---|---|
| Lifetime | 2 minutes |
| `room` | The match ID, never a wildcard |
| `identity` | A random ID made for this match, never a username or user ID |
| `roomJoin`, `canSubscribe`, `canPublish` | true |
| `canPublishSources` | `camera` only, so a microphone track is refused |
| `canPublishData` | false. Nose positions use our own WebSocket |

The app must publish its ARKit video with the source set to `camera`, or LiveKit will refuse it.

The lifetime only limits the **first** connection. LiveKit renews tokens for connected players, so an expiring token does not end a match. The server must end it.

**Close the room** the moment a match finishes or aborts, or a report, block or ban happens. Never wait for the apps to leave:

1. Remove both participants. On LiveKit Cloud this also cancels their tokens. On a self-hosted server it does not.
2. Call `DeleteRoom`.
3. If a call fails, retry it in the background. The sweep in section 7.7 is the safety net.

**Stop rooms from coming back.** LiveKit can create a room automatically when somebody joins, so a leftover token could reopen a deleted one. Turn automatic room creation off. Check the current documentation for how to do this on the chosen hosting. If it is not possible there, tell the owner and rely on token cancellation and the sweep.

---

## 8. Real-time protocol

One WebSocket per signed-in app: `GET /v1/ws`, using the access token in the `Authorization` header.

### Connection lifetime

The access token is checked when connecting, but a connection can outlive it. So the server ends connections itself:

| Event | What closes | Code sent first |
|---|---|---|
| Ban or restriction | Every connection of that user | `account_restricted` |
| Account deleted | Every connection of that user | `account_deleted` |
| Logout, or a stolen refresh token detected | Only that session's connection | `session_revoked` |
| The user connects from another device | The older connection | `session_replaced` |

- Send `error` with the code, then close the socket. Do not wait for the next HTTP request.
- Keep connections indexed by user and by session, so they can be found at once.
- As a backup, check every 60 seconds that each connection's session is still valid.
- If the player is in a match, a ban aborts it. Logout and deletion count as leaving.
- On these codes, the app must not reconnect automatically.

### Message format

Messages are JSON:

```json
{ "v": 1, "type": "match.offer", "id": "01J...", "data": { } }
```

Keep at least one example of every message in `protocol/fixtures/`. Rust and Swift tests must both decode all of them.

### App to server

| Type | Data |
|---|---|
| `queue.join`, `queue.leave` | none |
| `offer.accept`, `offer.skip` | `offerId` |
| `challenge.send` | `username` |
| `challenge.accept`, `challenge.decline`, `challenge.cancel` | `challengeId` |
| `match.ready` | `matchId` (camera and video are running) |
| `match.input` | `matchId`, `round`, `startTick`, `samples: [[x, y, visible], …]` |
| `match.leave` | `matchId` |
| `chat.send` | `username`, `clientId`, `text` |
| `time.ping` | `clientTime` |

### Server to app

| Type | Data |
|---|---|
| `queue.waiting` | none |
| `match.offer` | `offerId`, `opponent`, `expiresAt` |
| `challenge.received`, `challenge.closed` | `challengeId`, `from` or `reason` |
| `match.starting` | `matchId`, `opponent`, `videoUrl`, `videoToken`, `energy` |
| `match.state` | Everything needed to rejoin after a dropped connection: phase, round, seed, `startsAt`, scores, your past samples and a new `videoToken` |
| `match.game` | `game`, `lineup` (names to show on the roulette) |
| `round.start` | `round`, `seed`, `startsAt` (server time) |
| `match.input.opponent` | same as `match.input`, sent on to the other player |
| `round.score` | `tick`, `you`, `opponent` |
| `round.end` | `round`, `you`, `opponent`, `winner` |
| `match.end` | `winner`, `rounds`, `rewards`, `profile` |
| `match.aborted` | `reason`, `refunded` |
| `chat.message` | `username`, `messageId`, `clientId`, `text`, `sentAt` |
| `friend.request`, `friend.accepted`, `presence` | `username`, plus `status` for presence |
| `energy` | `current`, `nextAt` |
| `time.pong` | `clientTime`, `serverTime` |
| `error` | `code`, `message` |

The app estimates its clock difference from several `time.ping` replies, using the one with the shortest round trip. `startsAt` is always at least 3 seconds ahead.

---

## 9. REST API

Base path `/v1`. JSON, camelCase, UTC timestamps. Other players are identified by username only. Errors look like `{ "error": { "code": "username_taken", "message": "…" } }`.

| Method and path | Purpose |
|---|---|
| `POST /auth/apple` | Exchange `identityToken`, `authorizationCode` and `nonce` for our tokens |
| `POST /auth/refresh`, `POST /auth/logout` | Rotate or end the session |
| `GET /me`, `DELETE /me` | Own profile and energy, or delete the account |
| `POST /me/birthdate` | 18+ check. Can only be set once |
| `PUT /me/username`, `GET /usernames/{name}/available` | Choose a username |
| `POST /me/push-token` | Register for notifications |
| `GET /config` | Feature switches and minimum app version |
| `GET /players/{username}` | Exact match only |
| `GET /friends`, `DELETE /friends/{username}` | List or remove friends |
| `GET /friends/requests`, `POST /friends/requests` | List or send requests |
| `POST /friends/requests/{username}/accept`, `…/decline` | Answer a request |
| `GET /chats/{username}/messages?before=` | Message history, 50 at a time |
| `POST /chats/{username}/read` | Mark as read |
| `POST /reports` | `username`, `reason`, `matchId?` |
| `GET /blocks`, `POST /blocks`, `DELETE /blocks/{username}` | Manage blocks |

### Sign-in

1. Verify Apple's identity token against Apple's public keys. Check issuer, audience, expiry and nonce.
2. Check `restricted_identities` (section 11). If there is an active entry, return `account_restricted` and create nothing.
3. Exchange the authorization code at Apple's `/auth/token`. The code works once and expires after five minutes.
4. Store Apple's refresh token **encrypted**. It is needed later to delete the account properly, and it cannot be fetched again without a new sign-in.
5. Issue our own access token (15 minutes) and refresh token. The app keeps them in the Keychain.

### Refresh tokens

Each login is a **session**. Every refresh replaces the token, and used tokens are remembered (as hashes) so that reuse can be noticed.

| Token presented | Response |
|---|---|
| Current token | Mark it used and issue the next one |
| Used less than 30 seconds ago, and its replacement has never been used | Treat it as a lost reply: cancel the unused replacement and issue a new one |
| Any other used token | Treat it as **theft**: end that whole session, close its WebSocket and log a security event |
| Expired, unknown, or from an ended session | Refuse |

- Lock the session row while refreshing, so two requests cannot both succeed.
- Theft ends **that session only**. Logins on other devices keep working.
- The app sends only one refresh at a time. Other requests wait for its result.

### Birth date

- Store it with `UPDATE users SET birthdate = $1 … WHERE id = $2 AND birthdate IS NULL`. If no row changes, return `birthdate_already_set`. The database also blocks changes (section 10).
- If the user is under 18, add a restriction (section 11) and delete the account straight away. Do not keep the birth date.
- Honest typing mistakes are fixed by the owner with the review tool, never by the app.

### Deleting an account

`DELETE /me` runs in this order:

1. Leave any match in progress. This counts as a forfeit.
2. If the user is banned, or has an open report for `underage`, `nudity` or `harassment`, add a restriction **before** anything is removed.
3. Copy the encrypted Apple token to `apple_revocations`, then delete the user's data. Steps 2 and 3 are one transaction.
4. Close all connections with `account_deleted`.
5. A background job calls Apple's `/auth/revoke`, retries if it fails, and deletes the row when it succeeds.

Deletion must succeed for the user even if Apple cannot be reached.

### Development login

A development login may exist only behind a Cargo feature that is **off** in release builds. Add a test that proves release builds return 404 for it.

### Usernames

3 to 16 characters from `a–z`, `0–9`, `.` and `_`, starting with a letter. Stored in lower case and unique. Check against a blocklist and reserved words (`admin`, `support`, `faceoff`). One change every 30 days.

### Rate limits (starting values)

Player lookup: 20 a minute. Friend requests: 30 a day. Messages: 30 a minute. Reports: 20 a day. Sign-in: 60 a minute for each IP address, and 10 a minute for each Apple account once it is verified. The limit per address is higher because many phones on a mobile network can share one address.

### Finding the real IP address

Behind a load balancer, every request appears to come from the balancer, while headers can be faked by anyone.

- Set `TRUSTED_PROXY_CIDRS` and `CLIENT_IP_HEADER` for the chosen hosting.
- Read the header **only** when the direct connection comes from a trusted proxy. Otherwise use the connection's own address.
- With `X-Forwarded-For`, count back from the right past the trusted proxies. Never take the first entry.
- In production, refuse to start if these settings are missing.

---

## 10. Database

A starting point for the first migration. Improve it if needed, but keep the constraints.

```sql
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
```

Delete used refresh tokens once they expire, and `server_instances` rows after a day with no active matches.

Redis keys:

| Key | Contents | Expiry |
|---|---|---|
| `queue:random` | Sorted set of user IDs by join time | none |
| `skip:{a}:{b}` | Pair that should not be offered again | 10 min |
| `presence:{user}` | `online` or `in_match` | 60 s, refreshed |
| `rl:{action}:{user}` | Rate-limit counter | per rule |

Losing Redis must never lose permanent data.

---

## 11. Safety and privacy

This is a release requirement, not an extra. Random video with strangers is under close App Store review: read the current App Review Guideline 1.2 before starting milestones 7 and 8.

### Report

- Reasons: nudity or sexual content, harassment or bullying, seems to be under 18, cheating, something else.
- Sending a report also blocks the player. If a match is running, it ends at once and the video room closes.
- The reported player is never told who reported them. They see only that the match ended.
- An `underage` report immediately stops the reported account from random matching until a person has reviewed it.
- Three different players reporting the same account within 24 hours has the same effect.

### Block

- Ends any current match, removes the friendship and pending requests, and hides the chat for both players.
- Every lookup, queue pairing, challenge and message must check blocks **in both directions**. Put that check in one shared function and test every path that uses it.

### Review tool

Version 1 needs a small command-line tool that lists open reports, shows an account's report history, and dismisses, suspends or bans. Aim to handle every report within 24 hours.

### Restrictions that survive deletion

Without this, a banned or underage person could delete their account and sign up again with the same Apple ID.

- Store **HMAC-SHA256 of `apple_sub`** in `restricted_identities`. Never store the Apple ID itself there.
- The HMAC key is a server secret kept outside the database. Store its version, so the key can be replaced. When checking, try every version still in use.

| Situation | Reason | Lasts until |
|---|---|---|
| Account banned | `banned` | The ban ends. For permanent bans, see section 15 |
| Birth date shows under 18 | `underage` | The first day of the month after they turn 18, so the exact birth date is not kept |
| A reviewer confirms the person is under 18 | `underage` | Set by the reviewer |
| Account deleted while a serious report is open | `pending_review` | The report is handled |

- An unconfirmed `underage` report never creates an `underage` restriction by itself. It only pauses random matching.
- Dismissing a report removes its `pending_review` entry.
- A daily job deletes expired entries.
- The review tool can list and remove restrictions, for appeals and typing mistakes.

### Friend requests

Every way of sending a request, **including the button on the results screens**, uses the same server function. It checks blocks in both directions and the limit of 30 a day. If the players have blocked each other, the answer is the same as for a player who does not exist.

### Video content

`safety` defines a `VideoModerator` interface. The provider is an open decision (section 15). **Random matching stays off in production until a real provider is connected.** Do not record matches and do not store video frames.

### Privacy

- Face geometry stays on the phone. Only the nose position within the tile is sent, it is used only to play the match, and it is deleted when the match ends.
- Never use face data for identification, advertising or analytics.
- Do not log tokens, message text, birth dates or nose positions.
- Account deletion must work inside the app and remove personal data (section 9). The hashed entries above are the only exception, and the privacy policy must explain them.
- Never log Apple tokens, authorization codes or identity hashes.
- The app needs a privacy policy and terms that ban abusive content. The owner provides the text. Leave clearly marked placeholders.

### Random matching switch

`random_matching_enabled` comes from `GET /config` and is **off by default in production**. When it is off, the lobby shows Challenge a Friend as the main button and hides Find Match. The server must also refuse `queue.join`.

---

## 12. iOS app

### 12.1 Design

Match the images in `design/screens/`. They are the reference for layout and wording. The people in them are illustrations standing in for live video.

| Token | Value | Use |
|---|---|---|
| Background | `#0D0D10` | Screens |
| Sheet | `#18181D` | Bottom sheets, cards |
| Raised | `#2A2A31` | Secondary buttons, dividers |
| Field | `#24242B` | Text fields |
| Muted text | `#B4B4BE` | Secondary text |
| Accent | `#E02B52` | Main action on each screen |
| Online | `#3CCB7F` | Presence dot |

- Font: Figtree (bundle it and include its licence), weights 500 to 800.
- Controls over video use a dark blurred material. Buttons are full pills, 54 to 62 points high. Sheets have 30-point top corners.
- Smallest text is 12 points and the smallest touch target is 44 × 44 points.
- Support VoiceOver labels and Reduce Motion. With Reduce Motion on, the roulette goes straight to the result.

### 12.2 Screens

| Image | Screen |
|---|---|
| `01-lobby` | Lobby |
| `02-searching` | Searching |
| `03-accept-or-skip` | Offer |
| `04-matched` | Match starting |
| `05-roulette` | Roulette landing on Nose Catch |
| `06-nose-catch` | Live round |
| `07-result-win`, `08-result-loss` | Results |
| `09-out-of-energy` | No energy left |
| `10-challenge-friend`, `11-waiting-for-friend` | Private match |
| `12-friends`, `13-add-friend`, `14-chat` | Friends |
| `15-profile` | Profile |
| `16-safety-menu` to `19-report-sent` | Report and block |

**Not designed yet:** onboarding (sign in, birth date, username, camera permission), receiving a challenge, settings, account deletion, and connection problems. Build simple versions from the same tokens and list them for the owner to review.

### 12.3 Structure

- SwiftUI with `@Observable` models. One `AppModel` holds session, energy and connection state. Each feature has its own model.
- `MatchModel` is a state machine that mirrors section 7.1. Only server messages move it forward.
- Use Swift concurrency and turn on strict checking.
- `protocol NoseSource` has two implementations: `ARKitNoseSource`, and `DragNoseSource` for the simulator and tests. ARKit does not run in the simulator.

### 12.4 Camera path: the riskiest part

```
ARSession (front camera)
   |-- ARFrame.capturedImage -> LiveKit custom video source -> opponent
   |-- ARFrame.capturedImage -> own tile (mirrored)
   |-- ARFaceAnchor ----------> nose tip projected to the tile -> game-core and server
```

- ARKit owns the camera, so LiveKit must **not** open it as well. Send ARKit's frames to LiveKit.
- Convert the nose tip into field coordinates using the same mirroring and cropping as the visible video. Test this with fixed inputs.
- Video is mirrored on both phones, so x means the same thing for both players.
- Start at 540p and 30 frames a second. ARKit frames can stay at 60.
- **Match video and overlay delay.** Opponent nose positions arrive faster than opponent video, so the opponent's basket would run ahead of their face. Hold the opponent overlay back by an adjustable delay, starting at 200 ms, and tune it on real phones.
- **No microphone.** Never publish an audio track and never ask for microphone permission. Make sure the LiveKit SDK does not trigger the prompt either. Some upload checks require a microphone description because of code inside the video library. If that happens, add one and tell the owner.
- If the face is lost for more than 0.5 seconds, show "Move back into view".
- Check `ARFaceTrackingConfiguration.isSupported` at launch and show a clear message on unsupported phones.

### 12.5 Performance targets

Measured on an iPhone 12 or similar:

- 60 frames a second for the game, with fewer than 1% dropped frames
- Nose movement to basket movement under 50 ms on your own tile
- Opponent video delay under 300 ms on good Wi-Fi
- No serious thermal warning after 10 matches in a row

---

## 13. Milestones

Finish one completely before starting the next. "Done" means every check passes and the tests are committed.

### M0: Foundation
Workspace, folders, Docker Compose, configuration, the complete first migration from section 10, CI for Rust and iOS, and the script that builds the XCFramework.
**Done when:** `docker compose up` and `cargo test` pass on a clean checkout, and the iOS app launches showing a value returned from Rust.

### M1: Camera and video test. STOP
A throwaway app: ARKit face tracking, own tile, basket on the nose, two phones in one hard-coded LiveKit room, with nose positions sent to the other phone.
**Done when:** the owner has tested on two real iPhones and confirmed the targets in section 12.5.
**STOP.** Report the measurements and wait for the owner. If the targets are missed, propose fixes before building anything else.

### M2: Game rules
All of section 6, with the FFI wrapper.
**Done when:** the tests in section 14.1 pass, and Rust and Swift give identical results for the same recorded input.

### M3: Match server
WebSocket, development login, match state machine, scoring, energy, rewards, LiveKit rooms, and a test bot that can play a full match.
**Done when:** two bots finish 1,000 matches with no stuck match, no wrong energy and no wrong reward, and every timeout in section 7.2 has a test. Killing the server mid-match (`kill -9`) refunds both players after a restart, and no video room stays open.

### M4: Playable match on iPhone. STOP
Lobby, match starting, roulette, Nose Catch and results, connected to the real server with development accounts.
**Done when:** two phones finish a best of three, scores agree on both, and recovery works after Wi-Fi is switched off for 5 seconds.
**STOP.** The owner plays it and tunes speed, item chances and round length.

### M5: Accounts
Sign in with Apple, 18+ check, username, camera permission, energy screens, profile, account deletion.
Includes refresh-token reuse detection, closing connections on logout, Apple's authorization-code exchange, and token revocation on deletion.
**Done when:** a new user can go from install to lobby. An under-18 user cannot continue, change the date, or get in by deleting the account and signing up again. The owner has confirmed with a real Apple ID that deletion removes FaceOff from their Sign in with Apple list.

### M6: Friends
Search, requests, presence, challenges, private messages, push notifications.
**Done when:** only friends can message or challenge each other, enforced by server tests.

### M7: Safety
Report, block, automatic restrictions, the review tool, and text filtering for usernames and messages.
**Done when:** tests prove that blocked players cannot reach each other by any path in section 11, that a ban closes a live connection within 2 seconds, and that a banned user cannot return by deleting the account.

### M8: Random matching. STOP
Queue, offers, Accept or Skip, the server switch, and the `VideoModerator` provider.
**Done when:** a video token is never issued before both players accept, and turning the switch off removes the feature without an app update.
**STOP.** The owner reviews the current App Store rules before this is switched on in production.

### M9: Release preparation
Privacy details, terms and privacy screens, crash reporting without personal data, production deployment, backups, a load test, App Review notes with a demo account, and energy refill if its price has been decided.

---

## 14. Testing

### 14.1 `game-core`

- Known seeds give exactly the stored item sequence (golden files).
- Property tests: a score never drops below 0, an item is caught at most once, and both players always receive the same items.
- The two extremes: a player who never moves, and one who catches everything.
- Every tie path in section 6.6.
- A CI check that fails if `f32` or `f64` appears in the crate.

### 14.2 Server

- Integration tests run against real Postgres and Redis in containers.
- Two matches starting at once cannot spend the same energy twice.
- Finishing a match twice gives rewards once.
- Energy at exact boundaries: 19:59, 20:00, several hours, and already full.
- Many matches starting and finishing at once, with the same players in opposite order, never deadlock.
- Recovery sweep: a dead instance's matches are refunded exactly once, and a live instance's matches are left alone.
- Refresh tokens: normal use, a retry within 30 seconds, a late reuse, reuse after the replacement was used, and two requests at once.
- Birth date: a second attempt fails through the API and directly in the database.
- Deletion while banned, with an open serious report, and with Apple unreachable.
- Client address: direct connection, trusted proxy, and a faked header.
- Requests from the results screen: normal, blocked in each direction, and over the daily limit.
- Permission tests for every endpoint: signed out, wrong user, blocked user, banned user.

Against a real LiveKit server:

- A third participant cannot join, and a microphone track is refused.
- After a match ends, neither player can rejoin with an old token, and the room does not come back.

### 14.3 iOS

- Unit tests for the match state machine, nose-to-field conversion, clock difference and message decoding.
- UI tests with `DragNoseSource` and a fake server: lobby to results, report during a round, and out of energy.

### 14.4 Needs a person and real phones

Face tracking, video quality, delay, heat, and sign-in with Apple. Never report these as working without the owner's confirmation.

---

## 15. Open decisions

Use the default until the owner decides. Keep each one in configuration so it is easy to change.

| Question | Default |
|---|---|
| Energy recharge time | 20 minutes for each energy |
| Do both players pay for a friend challenge? | Yes, 1 each |
| Energy back when you report someone during a match? | Yes, at most twice a day |
| Rewards against the same opponent | Full rewards for the first 10 matches a day, then none |
| Energy refill price | **Undecided.** Hide the refill button until it is set. Use StoreKit when it is |
| Microphone audio during matches | **Off.** Turning it on later needs voice moderation, a permission prompt and another look at App Store rules |
| How long permanent bans are remembered after deletion | 24 months, then reviewed. Confirm with a lawyer |
| New accounts start with 5 energy, even after deleting an old one | Accepted as low risk |
| Statistics when a report ends a match | Neither player's change |
| Video moderation provider | **Undecided.** Blocks random matching in production |
| Age check beyond entering a birth date | **Undecided.** Look at Apple's current age-assurance options in M5 |
| What evidence, if any, is kept with a report | **None.** Do not add screenshots or clips without legal advice |
| Launch countries | **Undecided.** Affects privacy, age and online-safety law |
| Names of the other games | Blink Jump, Tilt Run, Tap Rush, Secret (placeholders) |

Privacy, age and online-safety rules need review by a qualified lawyer before launch.
