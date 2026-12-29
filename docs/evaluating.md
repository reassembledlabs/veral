# When is a passing test still the test you reviewed?

Imagine reviewing a change to password reset. You agreed that a link can be used once.
The implementation rejects a second attempt. Then someone asks a better question.
Could the service change the password **before** returning the error?

That question explains why the team wanted a second assertion. A month later, a
developer or a coding agent cleaning up the tests might see two calls to the same
function and decide that one check is redundant. The next review needs that earlier
decision, even if the person who made it is away.

## Follow one decision through the repository

1. **Write down the obligation.** [Requirement R-5](../veral-core/README.md#what-you-write)
   says the service must refuse the second use and leave the account unchanged.
   A requirement can name glossary terms and link to the outcome the team wants.
   The language checker can flag broken references and missing scenario links under
   the supplied schema. People decide if the wording is right.
2. **Choose an observable example.** [Scenario S-2](../veral-core/docs/04-scenarios.md#a-scenario)
   starts with a used link. Its two expected results concern the response and
   the password. Notice the narrowing already. An account could include a recovery
   address or a lockout counter. Checking the password alone leaves those questions open.
3. **Review the evidence.** In [the Rust tests](../examples/reset/s_2.rs), one assertion
   checks the return value and one compares the password with its original value.
   The demo records both assertions failing, then passing after the fix. In a real
   project a reviewer decides whether those tests are sufficient. Acceptance records
   the link between the scenario and the reviewed tests, called a *binding*.
4. **Revisit the decision when something changes.** The lock records hashes and
   test IDs. The event log records acceptance. Verification compares the current
   inputs with those records and considers runs for the current source fingerprint.
   The reviewer can use the reported reason to decide which part to revisit.

## What would bring this back to review?

Assume the approved example has an accepted binding. Re-emit the spec and run
the tests on the current tree after each independent change.

| Change | What to look for | Question for the reviewer |
|---|---|---|
| Refactor the implementation and keep the same checks passing | The pair can stay `bound` | Does the change need additional cases? |
| Remove the password assertion and keep both tests passing | `judge-changed` | What still checks the password? |
| Edit only a comment in the scenario test file | Also `judge-changed` | Can we accept this edit without changing the scenario? |
| Change the scenario’s expected result | `stale-scenario` | Do the tests exercise the new expectation? |
| Change the requirement’s response text | `stale-requirement` | Does the scenario still cover the obligation? |

A Git diff shows the deleted line. The binding tells CI which reviewed scenario and
requirement depended on the changed file. Veral cannot infer which obligation lost
coverage. A reviewer has to read the change.

## Is the extra review worth it?

Start with a rule where missing a check would be costly and the team can name
someone responsible for reviewing changes. Keep the scenario test file focused.
A shared file with frequent unrelated edits will generate more review work.
The team must also maintain the source and harness paths and protect the
configuration, locks and events in review. A recorded name does not authenticate a reviewer.

For a fast-changing prototype, the [requirements checker](../README.md#check-requirements-without-a-test-runner)
alone may be enough. It catches structural mistakes without maintaining bindings.
For a Rust project using cargo-nextest, [try the demo](../README.md#try-it-from-the-repository-root)
and [inspect the verification steps](../veral-verify/README.md#how-the-loop-works).
Before expanding to more scenarios, review how often the signal changed a decision
and how much time went into accepting harmless edits.

Veral’s own [binder pilot](../veral-core/specs/toolchain/README.md) illustrates the
boundary. Two scenarios run against the engine. Both remain drafts, so strict
verification currently counts neither as an accepted obligation.
