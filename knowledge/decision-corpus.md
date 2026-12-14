# Decision: a generated corpus in the repository, the owner's documents beside it, one measure command

**Decided:** 2026-11-25 (#09) · applies to `src-tauri/examples/corpus/`, `src-tauri/examples/measure/`, `fixtures/synthetic/`, `measurements/`

## Decision

- `npm run corpus` (the example `corpus`, seed 2026) writes `fixtures/synthetic/`: 30 invoices (every sixth at 7 %, five as scans whose page is a JPEG, the last an e-invoice with an embedded `factur-x.xml`), 12 payslips of one year and 6 statements of one account in two layouts (A with a sign, B with S and H). Every PDF has a JSON beside it with the right values as printed and the amounts in cents. Every name is invented, every IBAN only carries a valid check sum.
- The generator is a Cargo example, not part of the app. It uses the dev dependency `lopdf` to write PDFs, PDFium to render the page of a scan and `image` to encode it. The same seed gives the same bytes on one machine (tested by the example's own tests, which write the corpus twice on the machine that runs them, and `cargo test` and so the check run them). The five scans are drawn by the PDFium of that machine, so their bytes differ from one machine to the next though the seed is the same; every other file is the same everywhere. No check compares the corpus written on one machine with the one committed, and none may: the committed corpus is the one the committed measurements were taken on. **Decided on the owner's behalf** by the session of #197 on 2026-12-14, against drawing the scans without PDFium, which would need a rasterizer of text of its own in the generator for five files whose purpose is to have no text layer.
- `npm run measure` (the example `measure`) runs a reader over the corpus and writes, per kind and field, how many values it got right to `measurements/synthetic-<reader>.json`, which is committed. With `CORPUS_PRIVATE` set, the readers `text-layer`, `kind`, `code` and `e-invoice` measure the owner's folder too and write only to `measurements/private/`, which git ignores; `statements` and `model` take the owner's archive by `--archive` instead (decided on the owner's behalf on 2026-12-07, #195). A result holds counts, never a value, and a time or a count that failed is null, never a number. A reader the command does not know, and a copy (`--archive`, `--files`) a reader has no measurement of, are refused with what there is, and only the readers that read a PDF open PDFium.
- `cargo run --example corpus -- --payslip-faults --out fixtures/payslip-faults` writes 9 invented payslips in the five layouts whose faults #85 supposes, apart from the corpus so its measurements stay; measured into `measurements/payslip-faults/` (#85).
- The owner's private corpus is a folder of real documents with a JSON beside each in the same format. It never enters the repository (`decision-public-repository.md`).
- The one reader so far is `text-layer`: a field is right when its printed value stands in the text PDFium reads. It is the floor of stage 2. A value that is not in the text layer must come from reading the page as an image.
- `--reader commands --archive <copy>` times the commands the views call at start. Two of them answer within 100 ms on the owner's archive: the line of time of Start over 112 days (45 back, 66 ahead and today) and the steps of "Auswertungen" for a year. Until #184 this stood only in comments of the measure command.

## Why

In 1.0 no document had confirmed values when the automation was planned (0.12), so there was nothing to measure against, and measurements on the owner's archive were run by hand and kept nowhere (`decision-automatic-review.md` there). A generated corpus is in the repository from the first reader on, and the owner's corpus is measured with the same command.

## The first measurement

On 2026-11-25, `text-layer` on the synthetic corpus: every field of the 25 invoices with text, the 12 payslips and the 6 statements (32 bookings) right, 0 of 5 for every field of the scans, as expected. The file is `measurements/synthetic-text-layer.json`.

## The corpus written anew (#195)

On 2026-12-07 the invoices were drawn in every month, December too, where none fell in December, and the truth of a statement in the unknown layout names the period its PDF prints (from the first of the month). Of the 96 files 58 changed: 27 truth files and 28 PDFs of the invoices, and the truth files of the three statements of the unknown layout. One of the 28 is the scan `rechnung-29.pdf`, whose dates stayed: a scan is drawn by PDFium on the machine that writes the corpus, so its bytes differ between machines though the seed is the same. Taken again without a model: `text-layer`, `kind`, `code`, `e-invoice` and `statements`. Only `text-layer` moved, `statement.booking` from 32 of 32 to 77 of 77, since its file was older than the bookings of the statements. The measurements of the model and of the page images need a local model and were not taken again.
