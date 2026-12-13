# Review requirements against their sources

Read the actual sections, interface tables, flow diagrams, sequence diagrams, and tickets. For CloudDevOps, use the [nine-chapter review](fe-wiki-review.md) as a guide. Freeze the revision and retain the readable source. Use the project root as `source_root` for project documents, or a directory of read-only exports for external sources. For diagrams, preserve exact labels or verified transcripts and identify the original file, figure, and branch. Record missing pages and unreadable figures as incomplete evidence.

## Build the source map

Use a UTF-8, tab-separated `$artifacts/source-trace.tsv`. Each row contains a path relative to the source root, a one-based line or inclusive range such as `L3` or `L3-L5`, a verbatim excerpt on a cited line, a disposition, and a target. Keep headings and figure numbers in the derived design. Preserve original wording in citations regardless of language.

For example, the following frozen `docs/pause.md` contains two independently testable outcomes on one line.

```markdown
# Pause a sandbox
## Failure handling
If the agent is paused and the database update fails, return 204 and keep the agent paused.
## Retries
Automatic retries are supported.
## Scope
Notification settings are out of scope for this release.
```

```tsv
source	anchor	quote	disposition	target
docs/pause.md	L3	If the agent is paused and the database update fails, return 204 and keep the agent paused.	confirmed	PAUSE-07
docs/pause.md	L3	If the agent is paused and the database update fails, return 204 and keep the agent paused.	confirmed	PAUSE-08
docs/pause.md	L5	Automatic retries are supported.	pending	PAUSE-09-Q
docs/pause.md	L7	Notification settings are out of scope for this release.	excluded	The author excludes notification settings from this release.
```

Use `confirmed` with a confirmed ID, `pending` with an unresolved ID, or `excluded` with a concrete reason. If a ticket and a design jointly define one ID, add a row for each source. Give separate outcomes separate rows even when they have the same precondition. Descriptions may paraphrase faithfully. Link conflicting quotations to one pending ID and provide both locations, a distinguishing input, competing outcomes, and the decision needed.

Set `design` to the file or directory containing the table. Run the check from the consumer project root.

```sh
"$probe" specs trace "$design" "$source_root" "$artifacts/source-trace.tsv"
```

Follow diagnostics to repair missing or incorrect references and rerun. The CLI checks quotes, dispositions, ID status, and a source for each ID. An [independent reviewer](../agents/source-reviewer.md) must still check for omitted sentences and claims that exceed the evidence. Send unresolved differences with their locations to the owner.

## Review the pause example

| Derived requirement or new evidence | Judgment |
|---|---|
| Two IDs under the same failure condition specify HTTP 204 and a paused state observed through a status query. | Accept the faithful paraphrases and keep both IDs. |
| Only the 204 response is listed. | Add a confirmed requirement for the paused final state and test it separately. |
| The table adds a three-second deadline. | Remove the unsupported deadline. Keep the documented final state. Ask a question only if there is a real ambiguity affecting behavior. |
| The error table for the same revision and trigger requires 500, while the failure section requires 204. | Cite both and ask which response the caller should receive. Keep the response pending. The independent state requirement can still be verified. |

## Pin the reviewed sources

An added outcome after a quoted sentence may leave every citation valid. When `specs.trace-lock.v1` is available, pin the sources after reviewing their meaning for the same revision. This is useful across handoffs or Wiki changes. Choose a new path for each review. An existing lock is never overwritten.

```sh
trace="$artifacts/source-trace.tsv"
lock="$artifacts/source-lock.tsv"
"$probe" specs trace "$design" "$source_root" "$trace" --write-lock "$lock"
```

Before testing, auditing, or reusing an old mapping, check the saved record.

```sh
"$probe" specs trace "$design" "$source_root" "$trace" --check-lock "$lock"
```

Both modes validate the citations first. The lock covers the complete exported specification TSV, the mapping, and every referenced document in full, including sources used only for pending or excluded rows. SHA-256 covers the original mapping and source bytes, so line-ending changes count. A mismatch exits 2, identifies changed material, and leaves the old lock intact. Reread additions and edits even if quotes still match. Revisit affected IDs, decisions, and required cases before creating a new lock.

Only mapped sources are covered. Check the source inventory for new documents, diagrams, or previously missed commitments. Keep the revision, copies, and lock together. Digests detect drift. They cannot authenticate authors or prove that a review occurred.
