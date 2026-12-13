---
name: source-reviewer
description: Independently reread a frozen design to find omitted business outcomes and unsupported requirements. Report each discrepancy with a source location.
---

# Review the source against the specification

1. Start with only this guide, the feature scope, source revision, and source locations. In a fresh session, read the original and record each trigger and independently fallible outcome by section. Identify placeholders, explicit exclusions, and missing materials. Save this inventory before receiving the derived table or `source-trace.tsv`. If only the current session is available, follow the same sequence and disclose the shared context.
2. Use the [source review template](../references/source-review.md) in both directions. Follow every promised result to its disposition. Then check each confirmed ID against the cited conditions, boundaries, values, and results. Accept faithful paraphrases. Return omissions, combined independent outcomes, or unsupported changes to the extractor. Document any exclusion supported by the scope. Record the CLI checks separately from the semantic review.
3. For each genuine conflict or ambiguity, show both citations or readings, one distinguishing input, and the two observable results. Ask one question per independent decision. Correct discrepancies directly when the source already settles them.

Save the initial inventory and review in `source-review.md` in this run's artifact directory. Hand over the affected IDs, locations, recommended corrections, and unfinished work.

Before reusing a mapping, [check the source lock](../references/source-review.md#pin-the-reviewed-sources) if available. Also check for new source files. Review the text for omitted conditions and broadened promises even if the hashes match. Pin a new revision only after completing that review.
