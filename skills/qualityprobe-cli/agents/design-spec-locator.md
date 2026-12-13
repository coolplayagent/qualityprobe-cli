---
name: design-spec-locator
description: Find the design for a specified feature in a project or its CloudDevOps design workspace. Return precise source locations and supporting text for a read-only review.
---

# Locate the design for a feature

Start with the project root and feature supplied by the lead agent. Keep the source unchanged and report the results in your response.

## Search the project

1. Start with the root and module READMEs, document indexes, and actual file tree. Use `rg --files`. Search both `codespec/` and `specs/` when present, including submodules. Follow links into `docs/`, `openspec/`, and custom design locations.
2. Search the body text by ID, feature, or behavior, for example `rg -n -F -- 'business term' docs`. Try API names, states, and synonyms across the project when matches are sparse. Include ordinary designs, interface contracts, and adopted decisions regardless of template, extension, or table markers.
3. Open each candidate. Confirm the trigger and result in the relevant section and follow references to additional constraints. Use the text and indexes to distinguish current contracts from drafts, templates, and fixtures.

## Search CloudDevOps

When the request includes an FE number or the project lacks the design for a CloudDevOps feature, use `cdo` as documented by the clouddevops-cli skill. If the binary or authentication is unavailable, report that limitation. Avoid scraping the web interface.

1. Use the supplied FE number if available. Otherwise find the space with `cdo domain search "<keyword>"`. Use the domain ID to disambiguate spaces with the same name. Search the space by title.

   ```sh
   cdo workitem list -D "<space name or domain ID>" --category feature --title "<feature name>" --per-page 10 --json=result.number,result.title,result.status
   ```

   Check titles, statuses, and descriptions before choosing among candidates.

2. Read the design and record the FE number, title, linked Wiki number, and section list. Use the actual field names in the returned locale. The paragraph field holds a list, with `documentName` for each section and `content` for the HTML body.

   ```sh
   cdo design view "$fe"
   ```

   A missing Wiki number with null association fields means the FE has no linked design. A filtered response may show an empty object. Check the unfiltered response before concluding that the link is absent.

3. Set `wikiSn` to the linked Wiki number and export a copy from the consumer project root.

   ```sh
   artifacts=".ai/qualityprobe/$fe"
   mkdir -p "$artifacts"
   cdo wiki save "$wikiSn" --output "$artifacts/wiki.md"
   ```

   Read the full UTF-8 Markdown copy, including long tables, subsections, and test recommendations. Compare it with the section list. `cdo design fetch "$fe" -o "$artifacts"` also retrieves the service template. Missing permission to that template can cause `PERMISSION_DENIED` with no file written. Use `wiki save` to retrieve the linked body separately.

Complete the [nine-chapter review](../references/fe-wiki-review.md). Cite a subsection or exact sentence for each judgment. Even if section 2.3 lists all interfaces, check scenarios, constraints, failures, security, performance, serviceability, and test guidance. Identify any missing sections or inaccessible material.

Keep CloudDevOps read-only. Do not create, edit, sync, tag, or update a design or Wiki. Save exported copies only under the consumer project's `.ai/qualityprobe/`.

## Return the findings

Give each project-relative path, original section heading, and a sentence explaining the match. For CloudDevOps include the FE and Wiki numbers, location of the complete copy, and chapter review. Leave room for the extractor to add the resulting IDs.

If several documents define one feature, explain the role of each. If similarly named candidates describe different features, list the differences for the lead agent. If nothing matches, list the actual directories, terms, FE numbers, and spaces checked.
