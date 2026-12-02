# #143 Watched folders queue what they mark

**Goal:** A file a watched folder marks as seen always has its job, and the inbox and the downloads never delete a folder the owner watches.
**Requirements**: FA-32, FA-33, FA-78 · **Depends on**: #78

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- Portions of a first reading committed their marks, the jobs came only after all portions and their error was dropped.
- Moving the inbox onto a watched folder failed with an internal error.
- Switching the downloads on and off over a watched folder or the inbox deleted it.
- A link to a parent folder was walked again and again.

## Done when

- [x] Marks and jobs are written in one transaction per portion.
- [x] The inbox takes over a watched folder's row.
- [x] The downloads only flag and unflag a folder the owner watches.
- [x] Linked folders are walked once.
- [x] Tests.

## Evidence

Built, 2026-12-02. `folders::tests::the_inbox_moves_onto_a_watched_folder_and_the_downloads_never_take_one` and `a_link_to_a_folder_above_is_not_walked`; the jobs of a portion are written with its marks, which the existing tests of a watched folder pass through. Counts of the check in the commit.
