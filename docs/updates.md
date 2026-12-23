# Update Arc

Arc is designed to keep itself up to date automatically. You can change this in your settings.

## Auto-updates

By default, Arc checks for updates a few seconds after it starts, then every hour. When a new version is ready, Arc asks before it restarts into it, and shows what's new afterwards.

To check right away, open the Arc menu and select **Check for Updates**.

## How to Check Your Current Version

Open Settings with `Ctrl+,` (`Cmd+,`) and select **About**.

## How to Control Update Behavior

To turn off auto-updates, open Settings and turn off **Update Automatically**, or add this to your settings file:

```
"auto_update": false
```

Arc then only tells you when a new version is out.

## How Updates Are Kept Safe

- The list of new versions comes from Arc's GitHub releases, over HTTPS only.
- That list is signed. Arc checks the signature with a key built into the app and refuses any update it can't confirm is genuine.
- Each download is checked against the checksum in the signed list.
- Arc tries the new version before switching to it. If it doesn't start, Arc keeps the version you had.
