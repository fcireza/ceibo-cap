#!/bin/bash
# Decides whether a failed workflow run should be rerun automatically (see rerun-failed-runner-jobs.yml).
# stdin: the JSON of GET /repos/{repo}/actions/runs/{id}/attempts/{n}/jobs (one or more pages, concatenated).
# env:   RUN_ATTEMPT = the attempt that failed.
# Prints "rerun" or "skip: <reason>" and always exits 0 (exit 1 only if jq is missing or the JSON is invalid).
# Rerun ONLY when every failed or cancelled job is runner-starved: cancelled without ever getting a runner
# (empty runner_name and a null or 0 runner_id; the API reports 0 for a job that never got a runner). Any real failure means skip. Attempt 3 or later means skip (max 2 retries).
set -euo pipefail
attempt="${RUN_ATTEMPT:-}"
case "$attempt" in
  ''|*[!0-9]*) echo "skip: RUN_ATTEMPT is not a number ('$attempt')"; exit 0 ;;
esac
if [ "$attempt" -ge 3 ]; then echo "skip: attempt $attempt reached the retry cap (2 automatic reruns)"; exit 0; fi
input="$(cat)"
# No pipe here: "printf | grep -q" under pipefail fails with SIGPIPE on inputs larger than the pipe buffer.
case "$input" in *[![:space:]]*) ;; *) echo "skip: no jobs in the input"; exit 0 ;; esac
# One line per job that failed or was cancelled: "<starved|real> <name>".
bad="$(printf '%s' "$input" | jq -rs '
  [.[] | .jobs // [] | .[]]
  | map(select(.conclusion == "failure" or .conclusion == "cancelled"))
  | .[]
  | (if .conclusion == "cancelled" and ((.runner_name // "") == "") and ((.runner_id // 0) == 0)
     then "starved" else "real" end) + " " + (.name // "?")')"
if [ -z "$bad" ]; then echo "skip: no failed or cancelled jobs"; exit 0; fi
real="$(printf '%s\n' "$bad" | grep '^real ' || true)"
if [ -n "$real" ]; then
  echo "skip: real failure in $(printf '%s\n' "$real" | sed 's/^real //' | paste -sd, -)"
  exit 0
fi
echo "rerun"
