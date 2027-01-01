## 1. Reproduce

- [ ] 1.1 Capture the generated tsquery for 御坂 and test the post 64 title in an isolated API fixture under both sorts. Surface any query error in the test.

## 2. Match Han runs

- [ ] 2.1 Share Han segmentation across index and query paths. Test language hints, mixed scripts, single characters and disabled language features.
- [ ] 2.2 Enforce field boundaries in matching and ranking. Check title-only search, tenant visibility, pagination and all five content types.

## 3. Upgrade

- [ ] 3.1 Bump the tokenizer version and test resumable backfill on old entries in a disposable database.
- [ ] 3.2 Compare query plans and ranking, run Rust checks and document upgrade steps.
