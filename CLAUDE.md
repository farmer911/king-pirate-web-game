# CLAUDE.md

Claude Code reads this file; Gemini reads `GEMINI.md`. Both agents share one knowledge base, so project facts live only in `GEMINI.md` and rules only in `.agents/`. Edit those, never duplicate them here.

@GEMINI.md
@.agents/rules/00-core.md

## Claude-Specific Notes

- **Skills are shared with Gemini** in `.agents/skills/<name>/SKILL.md`. Claude Code does not auto-load that folder: when a task matches a row of the "Which Skill to Load" table in the core rules, Read that `SKILL.md` before starting.
- **Finding code (R10):** navigate via the `graphify` MCP server (`god_nodes` -> `query_graph` / `get_neighbors` -> `get_node`) to get `Source: <file> L<line>`, then Read only that node's line window (`StartLine`..`EndLine`). Use the `rea` MCP server for native binary analysis (`legacy-ref/battle/bin/battle`). Fall back to Grep only if the MCP server is absent.
- **Do not add `.claude/` rules or skills** that restate `.agents/`. One copy, or the two agents drift apart.
