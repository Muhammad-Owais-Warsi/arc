# External Agents

External agents are agents that work with Arc through the [Agent Client Protocol](https://agentclientprotocol.com) (ACP). Arc hosts the conversation and gives the agent Arc's own tools.

## Install from the ACP Registry

1. Open the Agent Panel with `Ctrl+Shift+/` (`Cmd+Shift+/`).
2. Open the agent list.
3. Search for an agent, or filter by **Installed** or **Not Installed**.
4. Select **Install**, then sign in the way the agent asks.

Some agents are a download that Arc checks before using. Others need [Node.js](https://nodejs.org) installed first. Agents that need `uv` can't be installed from Arc yet.

## Remove an External Agent

Open the agent list and select **Remove** next to the agent.

## Common Agents

The setup page offers these to start with:

- Claude Agent
- Codex
- GitHub Copilot
- Cursor

Many more are in the registry, such as Gemini CLI, OpenCode, goose, Qwen Code, Cline and Mistral Vibe.

## Add a Custom Agent

Add any ACP agent to `agent_servers` in your settings file:

```
"agent_servers": {
  "my-agent": { "type": "custom", "command": "my-agent", "args": ["--acp"] }
}
```

> **Note**: The agent must be able to connect to Arc's tools over HTTP. If it can't, Arc tells you it "can't connect to Arc's tools yet".
