# #142 Mail survives a broken round

**Goal:** An attachment taken from a mail always reaches the intake, and a round that hangs or panics never blocks the next one.
**Requirements**: FA-34, FA-35 · **Depends on**: #29, #31

Found in the bug hunt of the night to 2026-12-02, which the owner asked for ("Gehe auf ausführliche Bug suche mit subagents … Drehe die ganze App auf den Kopf"): six agents read the code area by area, each finding below was traced through its callers and callees.

## Found

- A mail was noted as taken (its row committed, its file staged) before its job existed; when a later fetch failed or the app quit, the job never came, the staged file was tidied away and the known mail was never looked at again.
- Only the connect had a timeout: a half-open connection blocked a round for good and every later round answered "werden gerade gelesen".
- The subject of a PayPal mail was cut at an index found in its lowercased text, which can panic on letters whose lowercase differs in length; the mail thread has no guard against a panic.

## Done when

- [ ] A mail is noted only together with its jobs, and a staged file of a known mail without a job is queued, not tidied.
- [ ] Each round has a timeout and `busy` is reset whatever happens.
- [ ] The subject is searched without changing its length; the mail and watcher threads catch a panic.
- [ ] Tests.

## Evidence

Open.
