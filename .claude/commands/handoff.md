# Create Session Handoff Document

Create a handoff document before ending this session.

Analyze everything we've worked on and write `.claude/HANDOFF.md` with:

1. **Goal** — what we're building overall
2. **Current State** — the current stage of `docs/PLAN.md`: what's done, in progress, blocked
3. **Next Steps** — exact numbered actions for the next session
4. **What Didn't Work** — approaches tried that failed (most important!)
5. **Files Modified** — list of changed files and what changed
6. **Important Context** — anything non-obvious the next agent must know
7. **Verification** — command to confirm current state works (usually `mise run check`)

Keep it under 200 lines. Be specific — vague handoffs waste time.

After writing, confirm the file path and tell me to start next session with:
`claude .claude/HANDOFF.md`
