# Troubleshooting

This guide covers common problems in Arc and how to fix them. If yours isn't here, [open an issue](https://github.com/Muhammad-Owais-Warsi/arc/issues).

## Retrieve Arc and System Information

When reporting a problem, include your Arc version and system details. Open the [command palette](https://muhammad-owais-warsi.github.io/arc/docs/command-palette.md) and run **arc: copy system specs into clipboard**, or open the Help menu and select **Copy System Specs**. Arc copies something like this, ready to paste into an issue:

```
Arc: v0.1.0 (release, 3b41dc2)
OS: Windows 10.0.26300
Memory: 15.3 GiB
Architecture: x86_64
GPU: AMD Radeon(TM) Graphics || AMD Corporation || 32.0.21045.35002
```

## Startup Issues

### Arc won't open the first time

Arc's installers aren't signed yet. On Windows, select **More info**, then **Run anyway**. On macOS, go to **System Settings**, **Privacy & Security**, and select **Open Anyway**.

### "Invalid settings file"

Your `settings.json` couldn't be read, so Arc started with the defaults. Open it with `Ctrl+Alt+,` (`Cmd+Alt+,`) and fix the mistake, or empty the file to get the defaults back.

## Agent Error Messages

### "needs Node.js"

This agent is installed with npm. Install [Node.js](https://nodejs.org), then try again.

### "Needs uv, which Arc can't install from yet"

Arc can't install agents that need `uv` yet. Add the agent yourself as a custom agent. See [External Agents](https://muhammad-owais-warsi.github.io/arc/docs/external-agents.md).

### "can't connect to Arc's tools yet"

The agent doesn't support connecting to Arc's tools. Try another agent.

### "Not supported on this platform"

The agent has no build for your operating system.

## Import Errors

### "This collection uses Postman's old v1 format"

Export it again from Postman as **Collection v2.1**.

### "This OpenAPI file has no paths to import"

The file describes no operations, so there's nothing to turn into requests.

### "Open a workspace first, then import into it."

Create or open a workspace, then import again.

## Git Issues

### "Git isn't installed, or Arc can't find it."

Install [Git](https://git-scm.com) and restart Arc.

### You can't create a branch

Make a first commit. Git can only keep more branches once there's a commit.

## Update Issues

### "Arc couldn't confirm this update is genuine"

The update list's signature didn't check out, so Arc refused it. Try again later, or download the latest version from the [download page](https://muhammad-owais-warsi.github.io/arc/#download).
