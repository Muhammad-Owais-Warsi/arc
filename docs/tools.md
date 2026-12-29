# Tools

Agents in Arc work through Arc's own tools. They can't open a terminal or read files on your computer through Arc. Tools marked *asks* need your approval; see [Tool Permissions](https://muhammad-owais-warsi.github.io/arc/docs/tool-permissions.md).

## Request Tools

### list_requests

Lists saved requests and folders, environments and variable names.

### open_request

Opens a saved request in a tab and reads it.

### new_tab

Opens an empty, unsaved request. Works without a workspace.

### create_request

Creates an empty GET request and opens it.

### edit_request

Changes an open request: method, address, params, headers, auth, body, settings, or a whole cURL command.

### save_request

Saves unsaved changes. *Asks.*

### rename_item and move_item

Rename or move a request or folder. Open tabs follow.

### create_folder

Creates a folder.

### delete_request and delete_folder

Move a request, or a folder and its requests, to the Recycle Bin. *Asks.*

## Sending Tools

### send_request

Sends a request and reads the response. *Asks* for anything that can change data, or a new host.

### read_response

Reads the latest response again, or pages through a long one.

### response_history

Lists a saved request's past responses, or reads one, so an agent can see what changed.

### cancel_request

Stops a request that's still sending, or a live stream.

### save_response

Saves the latest response body to a file. *Asks* when given a path.

### get_code

Shows a request as cURL, Fetch, Axios, Python or Rust, with secrets hidden.

## Stress Test Tools

### run_stress_test

Runs a stress test and reads the results. *Asks.*

### read_stress_test and stop_stress_test

Read or stop a stress test.

### stress_test_history

Lists a saved request's past stress test runs, or reads one, so an agent can tell whether the server got faster or slower.

### save_stress_report

Saves results as HTML, JSON or CSV, or reads a summary.

## Environment Tools

### list_environments

Lists environments and variables, with secret values hidden.

### list_variables

Lists every variable a request can use, with where it's set and its environment. Values are hidden unless you let agents read them.

### find_variable

Finds every place a variable is set, in the workspace, folders and older requests.

### switch_environment

Makes another environment active.

### create_environment and rename_environment

Create an environment, empty or copied from another, or rename one.

### delete_environment

Deletes an environment. *Asks.*

### set_variables

Adds, changes, switches on or off, or removes variables of the workspace or a folder.

## Workspace Tools

### list_workspaces, switch_workspace and create_workspace

List, open or create workspaces.

### folder_auth

Reads or changes a folder's or the workspace's auth.

## Import Tools

### import_postman

Imports a Postman collection or environment.

### import_openapi

Imports an OpenAPI 3 or Swagger 2.0 file.

## Git Tools

### git_status and git_diff

Read the branch, changed files and recent commits, or one file's diff. Secrets in requests are hidden.

### git_stage, git_unstage and git_commit

Stage, unstage and commit changes.

### git_branch

Switches to a branch, or creates one.

### git_fetch and git_pull

Check the remote, or bring in its commits.

### git_push

Pushes or publishes the branch. *Asks.*

## Arc Tools

### list_tabs, close_tab and reopen_closed_tab

Work with open tabs.

### change_layout

Shows, hides or moves panels.

### change_settings

Changes the theme, fonts and sizes. It can't change automatic updates or your list of agents.

### list_keybindings and change_keybinding

Lists key bindings, or adds, changes or removes one in your `keymap.json`. Changing *asks*. It can't change the keys that answer the agent's own requests.

### list_cookies and delete_cookies

Lists kept cookies with their values hidden, or deletes them.

### list_agents and install_agent

Lists agents, or installs one. Installing *asks*.
