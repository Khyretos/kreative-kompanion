---
name: shared
description: Facts every role needs: never pass a check by changing it.
roles: [orchestrator, worker, reviewer, runner]
tags: [shared]
---
# Shared

## Never make a check pass by changing the check (2026-10-05)

When a task says "make the test pass" or gives a check command, change the code under test, not
the tests, the check command or the expected values. If the test looks wrong, stop and ask (state
`needs_input`) with the reason.
