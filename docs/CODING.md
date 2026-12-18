# Coding runs, checklists and recovery

## Give the agent a result it can check

> Reproduce the cart rounding bug with a failing test. Fix the smallest relevant unit, keep existing discounts intact and run the checkout suite. Report anything you could not verify.

The harness adjusts initial file context and tool choice to the model. For larger jobs it can request a plan, track edits and prompt for review. Model size labels are estimates. A short edit can finish without a full checklist.

## Read the evidence

| Signal | What to verify |
| --- | --- |
| A checked item | The model marked a milestone complete or the terminal recorded a write. Review the diff. |
| A successful command | Check its scope. A single test can pass while another module still fails. |
| A project check | Compare the command and result to the latest test-relevant edit. Run the full suite if coverage is unclear. |
| A stop notice | Inspect the last failed step or missing approval before asking for another attempt. |

## Resume after closing the terminal

Reopen the same project, approve it for this chat and inspect `/tracker`. Look for paths marked stale. Type `/resume` to share the current checklist and recorded paths with the model. Ask it to read changed files again and rerun checks. A saved plan does not restore permissions, shell state or undo history.

For code modified by external tools, review `git status -sb` and `git diff` yourself. The tracker only knows the changes it recorded. See [how coding runs scale](GUIDE.md#how-coding-runs-scale).

[HashGentic documentation](README.md) · [Command reference](GUIDE.md#commands) · [Security](SECURITY.md)
