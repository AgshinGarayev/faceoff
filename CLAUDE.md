# FaceOff

Live 1v1 AR face-game for iPhone. Swift app, Rust server, shared Rust game rules, LiveKit video.
**Read `BLUEPRINT.md` before starting work.** It is the source of truth. If code and blueprint disagree, ask.

## How to work

- Work on one milestone at a time, in the order of BLUEPRINT section 13. Do not start the next one early.
- At the start of a milestone, write a short plan and list any questions. At the end, show which "Done when" checks pass.
- At every **STOP**, stop and wait for the owner.
- For anything listed in section 15, use the default and say so. Do not invent product rules.
- Look up current documentation for LiveKit, UniFFI, ARKit and App Store rules. Do not rely on memory.
- If the blueprint turns out to be wrong or impractical, explain why and propose a change before working around it.

## Rules that must never be broken

1. The server decides scores, energy, coins, trophies and results. Never trust the app for these.
2. No video token exists until both players have accepted. Tokens allow the camera only, never the microphone. The server closes the room itself.
3. Every path between two players checks blocks in both directions, using the shared function.
4. Other players are shown by username only.
5. `game-core` has no floating point, clock, I/O or outside randomness.
6. Face geometry never leaves the phone. Video is never recorded.
7. Random matching is off by default in production.
8. No secrets in the repository. Development login never ships in a release build.
9. Whenever two users' rows are locked, use the shared function that locks them in ID order.
10. Match endings, refunds and rewards must be safe to run twice.
11. Bans, logouts and deletions close live connections immediately.

## Commands

Keep this list correct.

```
docker compose up -d                  # Postgres, Redis, LiveKit
cargo test --workspace                # all Rust tests
cargo clippy --workspace -- -D warnings
cargo run -p server                   # start the server
scripts/check-no-floats.sh            # fail if game-core uses floating point
scripts/build-ios-core.sh             # rebuild the Swift package from game-core
scripts/test-ios.sh                   # build the app and run its tests (xcodebuild)
```

Run `scripts/build-ios-core.sh` once before opening `ios/FaceOff.xcodeproj` on a clean checkout.

## Code style

- Rust: `rustfmt` and `clippy` clean. No `unwrap` or `expect` outside tests and startup. Typed errors.
- Swift: strict concurrency on. No force unwraps. Views stay small and logic lives in models.
- Write the test with the change. Every bug fix includes a test that failed before it.
- Database changes are always new migrations. Never edit one that has been merged.
- Small commits, with a message that says why.

## Needs the owner

You cannot check these yourself, so ask and never claim they work:

- Anything on a real iPhone: face tracking, video, delay, heat
- Apple Developer account, signing, Sign in with Apple, push certificates
- LiveKit Cloud keys, production hosting, App Store submission
- Legal text and moderation policy
