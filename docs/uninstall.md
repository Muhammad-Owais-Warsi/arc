# Uninstall

This guide covers how to uninstall Arc on each operating system.

## macOS

### Standard Installation

Quit Arc, then drag it from Applications to the Trash.

### Removing User Data (Optional)

To remove all your settings, workspaces and agents, delete:

```
~/Library/Application Support/.arc-api-client
~/Library/Application Support/arc-api-client
```

## Linux

### Standard Uninstall

If you installed Arc with the installation script, run:

```
~/.local/lib/arc/install.sh --uninstall
```

### Removing User Data (Optional)

```
rm -rf ~/.config/.arc-api-client ~/.local/share/arc-api-client
```

## Windows

### Standard Installation

Open **Settings**, **Apps**, **Installed apps**, find Arc and select **Uninstall**.

### Removing User Data (Optional)

Delete these folders:

```
%APPDATA%\.arc-api-client
%LOCALAPPDATA%\arc-api-client
```

> **Warning**: Removing user data deletes your workspaces and requests. Back up any you want to keep first.
