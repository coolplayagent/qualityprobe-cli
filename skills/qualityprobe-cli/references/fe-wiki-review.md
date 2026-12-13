# Review an entire CloudDevOps feature Wiki

Read the exported Wiki against the chapter list in the design workspace. Add one row per chapter to a plain Markdown table in the derived design. Keep the chapter number and title, assessment, source location or quote, and requirement IDs. This table supports discovery, extraction, and handoff. Use `<!-- qualityprobe:requirements -->` only for the actual requirements tables.

Exports can contain empty headings, nonbreaking spaces, and relative image paths. The CLI skips empty headings, reports their filename, line number, and raw heading on stderr, and assigns later tables to the last valid section. It trims nonbreaking spaces at the edges of headings and cells. Resolve image paths relative to the copy. Include observable outcomes from diagrams under their source sections.

- **Behavior**. Record the conditions, results, subsection numbers, and IDs. Scenarios in 1.2, constraints in 2.1, and interfaces in 2.3 may complement each other. Check chapters 3 through 6 for failure handling, permissions, performance targets, and operational behavior. Chapter 9 may also define explicit expectations.
- **Placeholder**. Locate each empty heading, empty table, or unfilled prompt, including those within an otherwise substantive chapter.
- **Explicit exclusion**. Quote the author's scope statement. For background, open tasks, or filled sections without observable outcomes, retain the wording and mark it for clarification. Record missing pages, unreadable images, and permission gaps for follow-up.

Group marked three-column tables by the primary source of each behavior. The CLI exports the heading hierarchy in `section`. When a test recommendation repeats a requirement, reference the existing ID in the chapter table. If the text only suggests a load test, ask for a metric and threshold.

## Pause a sandbox

This teaching example summarizes all nine chapters in template order. For a real feature, record the actual FE and Wiki IDs, revision or export path, and assess each chapter from its contents. Here AG denotes the agent and DB denotes the database.

| Chapter | Example Wiki content | Assessment | IDs |
|---|---|---|---|
| 1 Requirements analysis | 1.2 Scenarios. The owner pauses a running sandbox and receives 204 on success. | Behavior | PAUSE-01, PAUSE-02 |
| 2 Solution design | 2.1.1 Constraints. Pausing preserves onTimeout, idleTimeout, and maxTimeout. 2.3 Detailed design contains only an empty table. | Behavior with a placeholder in 2.3 | PAUSE-05, PAUSE-09, PAUSE-10 |
| 3 Reliability and availability | If AG is already paused and the DB update fails, return 204 and keep AG paused. | Behavior | PAUSE-07, PAUSE-08 |
| 4 Security and privacy | 4.2.2 API security. Return 404 if the requester differs from the sandbox owner. | Behavior | PAUSE-06 |
| 5 Performance and cost | Enter performance targets here. | Placeholder | None |
| 6 Serviceability | This change does not affect serviceability. | Explicit exclusion | None |
| 7 Documentation | No documentation changes are in scope. | Explicit exclusion | None |
| 8 Stories and tasks | Empty table. | Placeholder | None |
| 9 Test recommendations | Attempt to pause with another owner's credentials and check for 404. | Behavior | PAUSE-06 |

Put the requirements in one `pause.spec.md`, grouped by source. The two IDs from chapter 3 share a failure condition. If only the 204 assertion passes, expect `PASS PAUSE-07` and `MISSING PAUSE-08`. Use a status query or another observable entry point to verify that AG remains paused.

~~~markdown
# Pause a sandbox

## 1.2 Scenarios

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| PAUSE-01 | pause | When the owner successfully pauses a running sandbox, return 204. |
| PAUSE-02 | pause | When the owner successfully pauses a running sandbox, its state becomes paused. |

## 2.1.1 Constraints

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| PAUSE-05 | pause | Pausing preserves the original onTimeout value. |
| PAUSE-09 | pause | Pausing preserves the original idleTimeout value. |
| PAUSE-10 | pause | Pausing preserves the original maxTimeout value. |

## 3 Reliability and availability

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| PAUSE-07 | pause | If AG is already paused and the DB update fails, return 204. |
| PAUSE-08 | pause | If AG is already paused and the DB update fails, AG remains paused. |

## 4.2.2 API security

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| PAUSE-06 | pause | A pause request from someone other than the sandbox owner returns 404. |
~~~

For another feature, only section 2.3 might describe interface behavior. Still account for every chapter. Extract only actual commitments and identify template prompts elsewhere as placeholders.
