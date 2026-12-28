# Tool Permissions

Arc decides which agent actions run right away and which need your approval. You can't loosen these rules, so an agent can't act on its own where it matters.

## How It Works

Reading things runs right away: listing requests, reading responses, checking Git status. Anything that sends, saves, deletes or reaches outside Arc asks first.

## Actions That Ask

| Action | When Arc asks |
|---|---|
| Sending a request | When the method can change data (anything but GET, HEAD or OPTIONS), or the host isn't the one the request was saved with |
| Saving a request | Always |
| Deleting a request, folder or environment | Always |
| Running a stress test | Always, showing the host and the pace |
| Pushing to Git | Always |
| Installing an agent | Always |
| Saving a response or report to a file | When the agent gives a path |

## Permission Request in the UI

When the agent asks, you'll see a card in the thread with these choices:

| Choice | Shortcut | What it does |
|---|---|---|
| Allow once | `Alt+Shift+A` | Allows just this action |
| Allow for this thread | `Alt+Shift+Q` | Allows this kind of request for the rest of the thread |
| Reject | `Alt+Shift+X` | Stops the action |

If anything changes while Arc waits for your answer, the action is cancelled.

## Agent Permission Requests

Agents also ask about their own actions, with their own choices. Arc shows those to you as they come.

> **Warning**: If you turn on an agent option that skips its own questions (such as "yolo" or "full access"), the agent won't ask you about its own actions. Arc still asks before saving, deleting or sending risky requests.

## Built-in Security Rules

These always apply:

- Agents see variable names such as `{{token}}`, not their values, unless you turn on **Let Agents Read Variable Values** in Settings. Agents can't turn it on themselves.
- Passwords, tokens, API keys and cookie values are shown to agents as `<hidden by Arc>`, in requests, responses, diffs and generated code.
- Agents can't change automatic updates or your list of agents.
