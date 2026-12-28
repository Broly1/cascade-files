# Changelog

## Unreleased

### Folders

- On disks that support it, such as Btrfs and XFS, a copy is instant and takes no extra space until one of the two files changes.
- Sparse files, such as virtual machine disks, stay sparse when copied.
- Choosing a folder and something inside it, as search results allow, copies or moves the folder once instead of handling the inner item twice.
- Moving to another disk only deletes the originals after the disk has written the copies, so a power cut or an unplugged USB stick cannot lose them. If the disk reports a failure, the originals stay.
- When an item with the same name is already there, Cascade asks: replace the file, merge the folders, keep both or skip. Merging never deletes what the folder had, and a file is only replaced once the new one is complete.
- Before copying, or moving to another disk, Cascade checks the free space and asks if it may not be enough.
- When an item cannot be copied or moved, Cascade asks: try again, skip it, skip every one that fails or cancel. What is skipped stays where it was.
- Folders with thousands of items use far less memory and open faster: only the items near the screen are drawn.
- After `Ctrl+L` was used once, changing folder no longer reopens the path field, which made `Ctrl+V` paste text into it instead of pasting the files.
- Pasting always says why when nothing can be pasted: no files copied, a clipboard that does not answer, a paste still running or a place that takes no files.
- Shortcuts such as `Ctrl+C` and `Ctrl+V` work with Cyrillic, Greek and other non-Latin keyboard layouts.

## 0.5.0 - 2026-12-28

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

- Previews and thumbnails moved from a shared folder in `/tmp`, readable by other users, to `~/.cache/cascade-files/previews`, readable only by you. The old folder is removed.
- The administrator password is requested only through the system's own `pkexec`, never one found in `PATH`.
- The update button opens only this project's GitHub pages, and says so when a link is refused.
- Copies never get wider permissions than the original, not even while they are being written.
- The local media server limits the size of requests, the time to send them and the number of connections.

### Folders

- A blank name is explained, and pressing Enter twice no longer reports an error for a folder that was created or opens what is behind the window.
- Dialogs show why a name was refused, close by clicking outside, and cannot be closed halfway through a request.
- Naming errors, the most common copy and move failures (missing item, no permission, read-only or full disk), ejecting, terminal, rotation and conversion errors are shown in your language.
- `Delete`, cut, copy and drag only act on items you can see: a search no longer leaves hidden items selected.
- Moving falls back to copy and delete only across disks, and keeps in the source whatever was not copied.
- Copies, and moves to another disk, keep the dates of files, folders and links, and the attributes programs store in them (`user.*`).
- A copy only gets its name once it is complete. If Cascade is closed or killed halfway, what is left is a hidden `.cascade-partial-…` item, not a file or folder that looks whole.
- A copy or move that fails says which file it was.
- A copy that fails or is cancelled removes its partial result. Pipes and sockets are refused instead of hanging the copy.
- A Filee conversion can be cancelled.
- The disk with the system is listed once, as File System, however it is divided: a partition mounted at several folders (such as Btrfs subvolumes) no longer shows up as `log` or another system folder.
- On Flatpak, File System shows your computer's own root, not the sandbox's, with the real paths. It needs a recent Flatpak (1.17 or later).
- The Trash also shows, restores and empties what was deleted on other connected disks, such as a USB drive. The cleaner counts it too.
- Where there is no Trash, such as some network folders, Cascade asks whether to delete permanently instead of only failing.
- A network drive that is slow to answer no longer goes missing from the Trash: its items appear once it answers, and until then the Trash and the cleaner say which drive is silent.
- The settings menu scrolls when it is taller than the window, so its last options can always be reached.
- Flatpak: network folders opened through GNOME (gvfs) can now be used.
- When an item cannot be moved to the Trash, the message includes the reason the system gave.
- Restore, delete and empty run one at a time, and the list is refreshed even when they fail.
- A double click no longer confirms a deletion, and removing a tag asks first.

### Window

- On window managers such as Sway, i3, Hyprland, niri, Mango and Umbriel, the corners are the ones set there, square or rounded, with no gap inside the border. On COSMIC they follow the Round, Slightly round or Square style.

### Accessibility

- The sidebar can be used with the keyboard.
- `Enter` and `Space` on a focused button only activate that button.
