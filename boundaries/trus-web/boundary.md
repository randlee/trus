# trus-web

Owns browser contract, history, diff and evidence views and the signed-in group workflow.
Uses browser wire types from trus-api-types and same-origin HTTP from trus-daemon.
trus-daemon serves the built UI and trus-integration verifies the browser workflow.
This boundary is reviewed in the plan. Rust boundary lint does not enforce it.
