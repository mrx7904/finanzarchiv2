# #172 Start expects in spans and windows, and awaits the next payslip

**Goal:** The line of time of Start says what is expected as honestly as it can be known: a balance in a span, a payment in the window of days its run kept, and the payslip that is due instead of old ones on the day they were read.
**Requirements**: FA-98, FA-89, FA-43 · **Depends on**: #89, #133, #34, #35

At the owner's word on 2026-12-02, with a picture of the running app: "Überarbeite bitte das Diagramm in Start. Ich möchte bessere Prognosen sehen. Und vielleicht besser Zeiträume statt genaue Daten (außer bei Abos), man kann ja nie 100% genau sein. Und ich verstehe die Gehaltsabrechnungen nicht so ganz. Wenn dann möchte ich die anstehenden sehen." The picture showed three payslips of 2024 and 2025 on today, the day they were read. The owner approved the plan before the work.

## Found

- What was expected were the recurring payments alone, so the line stayed above what a month really leaves: the purchases of every week were missing.
- Every expected payment stood on one day, also a bill that came on the 8th one month and the 12th the next.
- The expected line began tomorrow at the balance of the last statement, however old that was, and drew the days since as booked.
- On a copy of the owner's archive the run of the salary had ended with a month that paid much more, so no salary was expected at all, and "bis zum Gehalt" reckoned to an income that comes once a year.
- A document stood on the day it was read. A payslip of a past year read today stood on today, and no payslip that is due was shown: the session of 2026-12-01 had decided that no document is announced, in the owner's absence.

## Done when

- [x] What is expected begins the day after the last known day; the booked line ends there.
- [x] The everyday spending of a usual week counts in the expected balance, from the last 13 weeks beside the recurring payments, none with less than 4 weeks.
- [x] Every expected day has a low and a high beside its balance, and the window draws them as a band.
- [x] A recurring run knows how early and how late its payments came and the span of its last amounts; a run within 4 days has its day, every other a window.
- [x] A document whose own day lies more than 62 days before the day it came does not stand on the line.
- [x] The payslips that are due are awaited in the window of the days the last ones were paid on, never one that is filed, none without a filed payslip.
- [x] A salary with a bonus month stays one run, so Start expects it; the salary Start reckons to comes monthly.
- [x] "Geht raus bis zum Gehalt" and "Tiefster Stand bis dahin" count the everyday spending.
- [x] Tests in `recurring` and `days`, and of the words and paths in `src/start/line.test.ts`.
- [ ] The owner looks at Start on the real archive.

## Evidence

Built, 2026-12-02. `recurring::tests`: a subscription has its day and a bill that wanders a window, a missed payment does not widen it. `days::tests`: the span holds the expected balance and widens, what is expected starts the day after the last statement and is the same whatever the width, a subscription on its day and a bill in its window with the span taking it at its earliest and largest, a document of the past not on the day it came (a payslip, an invoice and a statement), the payslips that are due around the days the last were paid on and none that is filed, a salary paid the month after, a payslip no booking paid, payslips that stopped long ago. `recurring::tests`: a salary with a bonus month stays one salary, spending that jumps once is no payment of the run. Seen in the dev server with the stand-in of the core at S and M, light and dark. Counts of the check in the commit.
