# Rules for working on OpenFovea

For people and coding agents alike. People should also read [CONTRIBUTING.md](CONTRIBUTING.md).

## Start here

1. [docs/ROADMAP.md](docs/ROADMAP.md): where the project is and what comes next.
2. [docs/DECISIONS.md](docs/DECISIONS.md): what is settled and what still has to be proven.
3. [docs/research/](docs/research/): what was tried elsewhere and what failed. Check here before proposing a method.
4. `.local/`, if it exists: private notes for this machine, git-ignored. Never copy anything from it into a tracked file.

## Hard rules

| # | Rule | Checked by |
|---|---|---|
| 1 | **No face is ever recorded**, in any form, by any part, debug code included. Read [PRIVACY.md](PRIVACY.md) before touching camera code | Types in `crates/core`, `privacy-check`, review |
| 2 | **No network code in the app.** No telemetry, no update check, no model download at run time. A DLL that ships counts as the app | `privacy-check`, `deny.toml`, review |
| 3 | **Never commit pictures or recordings of a real person.** Tests use generated pictures | `.gitignore`, review |
| 4 | **Never inject into, hook or open another program**, games above all | Review |
| 5 | **No weights or data under a non-commercial or unclear licence.** Write the source and licence of every model file next to it | Review |
| 6 | **No claim without a measurement**, with before and after. Otherwise call it a target or an estimate | Review |
| 7 | **Do not weaken a check to make it pass.** Loosening `crates/privacy-check`, the bans in `deny.toml` or the limits in `crates/core/src/frame.rs` needs its own PR and a decision entry | Review |

## Before writing code

1. **Search first.** Extend what is there. Never add a second way to do the same thing.
2. **Find the cause.** Fix the place where it first goes wrong, not where it shows.
3. **Remove before adding.** Clear out dead code in the way, then build on what is left.
4. **Take the smallest change that fully solves it.** Small never means dropping a feature, an error case, a test or needed speed.
5. **Unsure which way works?** Try it in a throwaway script outside the repo, then build the winner properly.

## Comments

**The code has no comments, and a test enforces it.** That includes `///` and `//!`. If code needs explaining, rename, split or retype it until it does not. A reason or the origin of a number goes into a test name, `docs/` or the commit message.

Only two kinds pass, one line each:

- `// SAFETY:` on an `unsafe` block, since the compiler cannot check it.
- `// WHY:` on a line that looks wrong or removable but has to stay, when no name, type or test can show it. It says what breaks without the line, and has to be defended in review.

## What gets a change sent back

Read your own diff before anyone else does, and take out:

- A wrapper, trait, setting, parameter or dependency with only one user, or none yet.
- Code for a later feature, or an old path kept next to the new one.
- Checks for states the types already rule out, swallowed errors, and fallbacks that hide a failure.
- Tests that repeat the implementation, or still pass when the behaviour breaks.
- Renames, reformatting and refactoring that the change does not need.
- Numbers, sources or device behaviour that nobody checked. "Not tested" is a fine answer.

The same mistake twice means the repo has to stop it: a type first, then a lint or a test, a line in this file last.

## Code

- No `unsafe` outside a small wrapper around a Windows call.
- No `unwrap` or `expect` on anything that can fail while running. A lost camera or a missing eye is normal, not a crash.
- Check data once, where it enters. Trust the types after that.
- No allocation, locking or logging per frame in the live path without a benchmark showing the cost.
- Frames carry the camera's own timestamp. When the pipeline falls behind, drop old frames, never queue them.
- Name units: `width_mm`, `gaze_deg`, `lag_ms`.
- A new dependency needs a reason in the PR, and a look at whether it opens sockets, writes files or starts programs.
- Code that receives a whole camera picture puts it straight into a `FullFrame`: no second buffer, no logging, no early return that skips the wipe.
- `core` depends on nothing else here. `vision`, `capture`, `gaze` and `overlay` depend on `core` and not on each other.

## Accuracy and speed work

Follow [docs/BENCHMARK.md](docs/BENCHMARK.md). Write down the pass mark first, change one thing at a time, and keep it or take it out completely. List every try in the PR, failed ones too.

## Before every commit

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

Green checks are not proof. Run the thing itself and look at the result.

## Commits and PRs

- `type(scope): short summary`, lowercase, no full stop. Types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert.
- One logical change per commit, one topic per PR. Branch from `main`: `feat/...`, `fix/...`, `docs/...`.
- The body says what changed and why, and ends with `Verified:` and what was run.
- No em dashes and no emoji in docs, commits or code. Dates are YY.MM.DD.

## Extra rules for agents

- **Do not open issues or PRs on your own.** A person reads, runs and submits the work, and answers for it.
- A review finding counts only with a command or test that shows it. No findings is a valid result.
- Do not run, automate or copy from a commercial tracker whose licence bars it, Beam Eye Tracker included.
- Ask before installing tools, changing a device's settings, or running anything that needs a person looking at the screen.
