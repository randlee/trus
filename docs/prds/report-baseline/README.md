# Report baseline

Open [pages.html](pages.html). It is the current baseline, approved on 2026-12-24. One file holds
the type list, the type page and the approval screen, and every page in it has its own address.
[Sign in](sign-in.html) still shows the login entry point.

In pages.html the fields and code are trus's own types. All statuses, descriptions, evidence and
sign-offs, CaseReport 0.1 and the 1,000 type view are simulated. Two parts of the product differ:
the type list says which version a definition changed from, and the type page and approval screen
show the field changes; a description appears only when the submitted schema has one.

Changes to presentation go here first. Product pages follow the baseline.

## Earlier baseline

[home.html](home.html), [types.html](types.html), [type.html](type.html) and
[evidence-report.html](evidence-report.html) are kept as history. pages.html replaces them.
Their repository examples trace to trus commit 9d89a69. The workflow and QA results in them are
simulated, and the CreateWidget 0.2 example adds a sample optional description field.
