# Changelog

## Unreleased

### Cleaner

- Pick exactly which caches to delete, and confirm the list by name before anything is removed. The list is scanned again before asking.
- Caches and Trash items that show up after you looked are left out and announced, never deleted unseen.
- The password is asked first; if it is cancelled, refused or cannot be asked at all, nothing of yours is deleted.
- Mount points (including bind mounts and single mounted files) are never entered or deleted.
- **Behavior change:** old files in `/tmp` are no longer selected by default.
- **Behavior change:** `~/.cache/thumbnails`, `~/.var/app/<app>/cache`, `Trash/files` and `Trash/info` that are symbolic links (for example to another disk) are now left untouched.
- **Behavior change:** a custom `XDG_CACHE_HOME` is only used if the folder itself is named as a cache (`cache`, `*-cache`, `*_cache`, `*.cache`) and does not cover your home folder; otherwise `~/.cache` is used.
- Symbolic links at `~/.cache` (pointing to a folder not named as a cache), at `~/.var/app` (pointing to a folder that is not a `.var/app`) and at `Trash` are left untouched. A linked Trash is explained instead of looking empty.
- `/tmp` cleanup skips hidden, lock and PID files, and anything that arrived in the last 24 hours.
- "Empty Trash" in the file manager follows the same rules as the cleaner: it refuses links and keeps restore info for files it could not delete.
- Emptying the Trash now also removes your own read-only folders, shows failures in your language, and ignores files that were already gone.
- "Delete permanently" follows those rules too: it refuses links, removes read-only folders and lists what failed in a window.
- `/tmp` files known to be open or mapped in memory by one of your programs are kept. Not every program can be checked, so the confirmation asks you to close them first.
- On Flatpak, the Trash and the cache folder used are the system ones.
- Protected items (links and mounts) are reported as notices, not as failures.
- The scan no longer promises space held by hard links or sparse files, and says when a size is only a minimum or an estimate.
- The result tells apart a full, partial, stopped or fully protected cleanup, and the list is scanned again even if the cleanup fails.
- `F5` scans again while the cleaner is open.
- The Trash counts items, not every file inside them.

### Security

- The administrator password is requested only through the system's own `pkexec`, never one found in `PATH`.

### Trash and selection

- `Delete`, cut, copy and drag only act on items you can see: a search no longer leaves hidden items selected.
- Restore, delete and empty run one at a time, and the list is refreshed even when they fail.
