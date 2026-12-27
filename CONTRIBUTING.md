# Contributing

Help is welcome, most of all tests with different cameras, glasses, lighting and faces. A good report with benchmark output is worth as much as code.

## Before you start

- **Small fix?** Open a PR.
- **Anything bigger** (new feature, new method, new dependency, changed behaviour)? Open an issue first and wait for the `accepted` label. A linked issue without it does not count.
- **Two open PRs at a time** until two of yours are merged.
- **A PR may be closed without an explanation**, whether or not AI was used. Reviewing is the slowest part of this project.
- Read [AGENTS.md](AGENTS.md) for the code rules, [docs/DECISIONS.md](docs/DECISIONS.md) for what is settled and [docs/ROADMAP.md](docs/ROADMAP.md) for what comes next.

## Never post faces or eyes

No pictures or recordings of a face or an eye in issues, PRs or commits, your own included. The iris can identify you. Numbers and benchmark output are enough. Posts with such pictures get removed.

## AI help

AI tools are fine. Unread AI output is not.

- **Say so.** Name the tool and what it did in the PR or issue.
- **Understand it.** You have read every line, run it, and can explain it in your own words.
- **Send it yourself.** No issues, PRs, reviews or comments from agents acting on their own.
- **Nothing made up.** An invented bug, benchmark, source or security report gets closed, and the account blocked.
- Write the description yourself. Three honest sentences beat a generated page.

These rules borrow from the policies of Ghostty, Zed and curl.

## How a PR is judged

In this order. The first "no" ends the review.

1. **Wanted.** A small fix, or an issue with the `accepted` label.
2. **Proven.** The proof from the table below, not only green checks.
3. **Small.** The smallest change that fully does the job, nothing added for later.
4. **Clean.** [No comments](AGENTS.md#comments), and nothing from the list of [what gets a change sent back](AGENTS.md#what-gets-a-change-sent-back).

This holds for my own changes too.

## Claims need proof

| Change | Proof in the PR |
|---|---|
| Accuracy | Benchmark output before and after, same person, camera and screen, at least five sessions each, alternating. Failed tries listed too |
| Speed | Timing before and after, with the CPU and camera named |
| Overlay or calibration screen | A screenshot with no face or eyes in it |
| Bug fix | A test that fails without the fix, or the steps if a test is not possible |

How accuracy is measured is in [docs/BENCHMARK.md](docs/BENCHMARK.md). There is no tracker in this repository to improve yet. Until there is, accuracy PRs wait.

## Checks

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

CI runs the same. `cargo deny` needs `cargo install cargo-deny --locked`. If your Rust is too old for its newest version, use `--version 0.21.0`.

## Commits

`type(scope): short summary`, one logical change each. Details are in [AGENTS.md](AGENTS.md#commits-and-prs).

## Licence

Unless you say otherwise, any contribution you intentionally submit for inclusion in this project, as defined in the Apache-2.0 licence, is dual licensed under MIT and Apache-2.0, without any additional terms or conditions.

Only send work you have the right to share. Models and data need a licence that allows commercial use.
