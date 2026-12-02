# Agent rules

## Feature parity
- Any new feature must be implemented at parity on every supported platform (macOS, Windows, Linux X11, GNOME extension) in the same change.
- If a feature is requested for only one system, do not implement it elsewhere and do not skip the others silently: record the missing platforms as possible technical debt in `odd/tasks/parity-gaps.md` (a new row under "Remaining differences" or an S#/T# entry, following its format) plus a Log line quoting the request verbatim.
