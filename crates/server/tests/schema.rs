//! The rules that the database itself must enforce (BLUEPRINT section 10).

// The `allow-unwrap-in-tests` setting does not reach helpers in these files.
#![allow(clippy::unwrap_used)]

use sqlx::{PgPool, postgres::PgQueryResult};
use uuid::Uuid;

async fn add_user(db: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, apple_sub) VALUES ($1, $2)")
        .bind(id)
        .bind(id.to_string())
        .execute(db)
        .await
        .unwrap();
    id
}

async fn set(db: &PgPool, sql: &'static str, id: Uuid) -> Result<PgQueryResult, sqlx::Error> {
    sqlx::query(sql).bind(id).execute(db).await
}

/// The name of the constraint that refused the change.
fn constraint(result: Result<PgQueryResult, sqlx::Error>) -> String {
    let error = result.unwrap_err();
    error
        .as_database_error()
        .and_then(|e| e.constraint())
        .unwrap_or_else(|| panic!("not a constraint error: {error}"))
        .to_owned()
}

#[sqlx::test]
async fn creates_every_table(db: PgPool) {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_name <> '_sqlx_migrations'
         ORDER BY table_name",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        tables,
        [
            "apple_revocations",
            "blocks",
            "friend_requests",
            "friendships",
            "match_rounds",
            "matches",
            "messages",
            "push_tokens",
            "refresh_tokens",
            "reports",
            "restricted_identities",
            "server_instances",
            "sessions",
            "users",
        ]
    );
}

#[sqlx::test]
async fn birthdate_can_be_set_once_and_never_changed(db: PgPool) {
    let id = add_user(&db).await;
    set(
        &db,
        "UPDATE users SET birthdate = '2000-01-01' WHERE id = $1",
        id,
    )
    .await
    .unwrap();
    for sql in [
        "UPDATE users SET birthdate = '1990-01-01' WHERE id = $1",
        "UPDATE users SET birthdate = NULL WHERE id = $1",
    ] {
        let error = set(&db, sql, id).await.unwrap_err();
        assert!(
            error.to_string().contains("birthdate_already_set"),
            "{error}"
        );
    }
}

#[sqlx::test]
async fn energy_stays_between_zero_and_five(db: PgPool) {
    let id = add_user(&db).await;
    for sql in [
        "UPDATE users SET energy = energy + 1 WHERE id = $1",
        "UPDATE users SET energy = -1 WHERE id = $1",
    ] {
        assert_eq!(constraint(set(&db, sql, id).await), "users_energy_check");
    }
}

#[sqlx::test]
async fn username_must_follow_the_rules(db: PgPool) {
    let id = add_user(&db).await;
    let rename = |name: &'static str| {
        sqlx::query("UPDATE users SET username = $1 WHERE id = $2")
            .bind(name)
            .bind(id)
            .execute(&db)
    };
    for name in ["sam", "sam.wav", "a_2345678901234.", "a1234567890123_z"] {
        rename(name).await.unwrap();
    }
    for name in [
        "",
        "ab",
        "Sam",
        "1sam",
        ".sam",
        "sam wav",
        "sam\n",
        "a1234567890123456",
    ] {
        assert_eq!(
            constraint(rename(name).await),
            "users_username_format",
            "{name:?}"
        );
    }
}

#[sqlx::test]
async fn a_session_has_at_most_one_live_refresh_token(db: PgPool) {
    let user = add_user(&db).await;
    let session = Uuid::now_v7();
    sqlx::query("INSERT INTO sessions (id, user_id) VALUES ($1, $2)")
        .bind(session)
        .bind(user)
        .execute(&db)
        .await
        .unwrap();
    let issue = |hash: &'static [u8]| {
        sqlx::query(
            "INSERT INTO refresh_tokens (token_hash, session_id, expires_at)
             VALUES ($1, $2, now() + interval '30 days')",
        )
        .bind(hash)
        .bind(session)
        .execute(&db)
    };
    issue(b"first").await.unwrap();
    assert_eq!(
        constraint(issue(b"second").await),
        "refresh_tokens_live_idx"
    );

    set(
        &db,
        "UPDATE refresh_tokens SET used_at = now() WHERE session_id = $1",
        session,
    )
    .await
    .unwrap();
    issue(b"second").await.unwrap();
}

#[sqlx::test]
async fn a_friendship_is_stored_once(db: PgPool) {
    let (a, b) = (add_user(&db).await, add_user(&db).await);
    let (low, high) = (a.min(b), a.max(b));
    let befriend = |x: Uuid, y: Uuid| {
        sqlx::query("INSERT INTO friendships (user_a, user_b) VALUES ($1, $2)")
            .bind(x)
            .bind(y)
            .execute(&db)
    };
    assert_eq!(constraint(befriend(high, low).await), "friendships_check");
    befriend(low, high).await.unwrap();
}

#[sqlx::test]
async fn a_report_outlives_the_reported_account(db: PgPool) {
    let (reporter, reported) = (add_user(&db).await, add_user(&db).await);
    sqlx::query(
        "INSERT INTO reports (id, reporter, reported, reported_identity_hash, key_version, reason)
         VALUES ($1, $2, $3, 'hash', 1, 'nudity')",
    )
    .bind(Uuid::now_v7())
    .bind(reporter)
    .bind(reported)
    .execute(&db)
    .await
    .unwrap();
    set(&db, "DELETE FROM users WHERE id = $1", reported)
        .await
        .unwrap();

    let (account, hash): (Option<Uuid>, Vec<u8>) =
        sqlx::query_as("SELECT reported, reported_identity_hash FROM reports")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(account, None);
    assert_eq!(hash, b"hash");
}
