# AI: assistance and MCP

All of it is optional. Agents that work on issues have [a page of their own](agents.md).

## AI assistance

Thread summaries and searching in plain words use one model for the whole server:

| Model | Settings |
|---|---|
| **Claude** (Anthropic API) | `TASKCRAFT_AI_PROVIDER=anthropic`, `TASKCRAFT_AI_API_KEY=sk-ant-…`; `TASKCRAFT_AI_MODEL` defaults to `claude-opus-5-5`, and a refusal is answered by a fallback model on Anthropic's side |
| **A model in your network**: Ollama, llama.cpp's server, vLLM, LM Studio, LocalAI | `TASKCRAFT_AI_PROVIDER=openai-compatible`, `TASKCRAFT_AI_BASE_URL=http://ollama:11434/v1` (the server's OpenAI-compatible address, usually ending in `/v1`), `TASKCRAFT_AI_MODEL=llama3.1` |
| **Another hosted service** with an OpenAI-compatible API | `openai-compatible`, its address, model and `TASKCRAFT_AI_API_KEY` |

TaskCraft calls `POST /v1/messages` (Anthropic) or `POST {base}/chat/completions`. For the
search it asks for a JSON answer with a schema; servers that don't take one are asked again for
plain JSON, and the reasoning some models write first (`<think>…</think>`) is left out. Smaller
local models answer more slowly and write simpler queries: give them time
(`TASKCRAFT_AI_TIMEOUT_SECS`) and check the query they wrote — it stays in the search field.
A thread is summarized whole, so give a local model a long context: Ollama's default can be
short and cuts longer prompts without a word (e.g. `OLLAMA_CONTEXT_LENGTH=32768`).
*Administration → Overview → Features* shows which model is set up and whether it runs in your
own network; the workspace can turn AI off there.

## AI assistants (MCP)

TaskCraft has a built-in [MCP](https://modelcontextprotocol.io) server at `/api/mcp` (also
`/api/v1/mcp`; streamable HTTP, stateless, so any replica answers). Create a personal API token
(*Profile & settings → API tokens*) and point your MCP client at it:

```bash
claude mcp add --transport http taskcraft https://tasks.example.com/api/mcp --header "Authorization: Bearer tct_…"
```

or in a project's `.mcp.json` (shared with the team; each person sets `TASKCRAFT_TOKEN`):

```json
{
  "mcpServers": {
    "taskcraft": {
      "type": "http",
      "url": "https://tasks.example.com/api/mcp",
      "headers": {"Authorization": "Bearer ${TASKCRAFT_TOKEN}"}
    }
  }
}
```

Claude Desktop starts local (stdio) servers from `claude_desktop_config.json`; connect it through
the `mcp-remote` bridge (needs Node.js):

```json
{
  "mcpServers": {
    "taskcraft": {
      "command": "npx",
      "args": ["-y", "mcp-remote", "https://tasks.example.com/api/mcp", "--header", "Authorization:${AUTH}"],
      "env": {"AUTH": "Bearer tct_…"}
    }
  }
}
```

Tools: `search_issues` (TQL, explained in the tool's description), `get_issue` (fields, description
as Markdown, sub-tasks, links, development links, comments), `create_issue` and `update_issue`
(types, statuses, sprints and people by name; restricted workflows apply), `add_comment`
(Markdown), `log_work`, `list_projects` (statuses, types, running sprint; one project's full setup),
`get_sprint`, `get_board`, `run_report` (overview, burndown, velocity, cumulative flow, cycle time,
created vs resolved, workload as JSON). Every call runs with the token owner's permissions; give an
assistant that should only look a **read-only** token: the changing tools then refuse. The server
only answers for its own host names (`TASKCRAFT_BASE_URL`, localhost), against DNS rebinding.
