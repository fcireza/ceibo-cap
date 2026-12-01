# release-resilience: CI and Release recover from runner shortages and package download flakes
Stops the two recurring transient failures that needed manual reruns of CI and Release.

## Specs
- S1: "solucuona a futuro ese build"
- S2 (derived, not a user quote): two transient failures must stop needing manual reruns. (1) GitHub cancels a job that waits ~15 minutes for a hosted macOS runner and gets none (runs 46693873734 appcast, 46749393557 build-macos, 46693873539 macos: `conclusion: cancelled`, empty `runner_name`, `runner_id` 0), regardless of `timeout-minutes`; rerunning the failed jobs fixes it. (2) The macOS CI job fails with `error: failed downloading 'https://github.com/sparkle-project/Sparkle/releases/download/2.10.1/Sparkle-for-Swift-Package-Manager.zip' which is required by binary target 'Sparkle'` (run 46693873539, PR #29); a plain rerun fixes it. Real failures must never be rerun automatically, retries are capped, and job names, artifacts, SHA pinning, least-privilege permissions and zizmor stay as they are.

## Tasks
- [x] T1 (commit: aeb97c1) (S2) Workflow `rerun-failed-runner-jobs.yml` on `workflow_run` of CI and Release: reruns failed jobs (`gh run rerun --failed`) only when every failed/cancelled job never got a runner, attempt < 3, same repository, `push`/`pull_request`; decision in `Builds/release/should-rerun-failed.sh` with fixture tests in `test-release-scripts.sh`
- [x] T2 (commit: aeb97c1) (S1,S2) `swift build` retried once after 20 s in `Builds/macos/build.sh` and the CI `Build` step; a second failure keeps failing
- [x] T3 (commit: aeb97c1) (S2) `docs/RELEASING.md` section "Runner shortages and flakes": wait cap, the workflow, the 2-retry cap, real failures never rerun, manual `gh run rerun <id> --failed`

## Log
- L1: "solucuona a futuro ese build"
- L2: The jobs API reports `runner_id: 0` (not null) and `runner_name: ""` for a job that never got a runner (checked read-only on runs 46749393557, 46693873539, 46693873734; the decision script returns `rerun` for all three attempt-1 job lists). The Sparkle download case is handled by the build retry, not by the rerun workflow (detecting it needs the job log).
- L3: checkboxes reconciled against main, 2026-12-01. Evidence: .github/workflows/rerun-failed-runner-jobs.yml:13-52 with Builds/release/should-rerun-failed.sh; Builds/macos/build.sh:5-33 retry() and .github/workflows/ci.yml:32-35; docs/RELEASING.md:39 "Runner shortages and flakes".
