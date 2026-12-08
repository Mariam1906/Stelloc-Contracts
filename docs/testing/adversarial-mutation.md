# Authorization and malicious-action testing (#30–#31)

This contributor test suite deliberately distinguishes **mocked signer authorization**
from a real permission check: `Env::mock_all_auths()` is used for fixture
setup only. Security-specific tests use `client.mock_auths` with a precise
contract, function, arguments and signer; absent or wrong authorizations must
fail. Tests also inspect the recorded authorization roots.

## Adversarial scenarios

| Scenario | Expected denial and evidence |
| --- | --- |
| Missing allocation owner signature | No allocation or partial state; `scoped_authorization_rejects_impersonation_and_argument_substitution` |
| Valid signature by unrelated address | Not transferable; same test |
| Owner signs different arguments / amount | Authorization entry bound to signed root; same test |
| Single governance signer attempts quorum action | No global pause, requires both distinct authorized signers; `governance_requires_authentication_of_each_independent_quorum_signer` |
| Requester impersonates payment approver | No approved payment even when owner signs; `requester_cannot_sign_as_payment_approver` |
| Owner-only or approver-only recipient-policy change | Scheduling denied until both sign; `allocation_policy_change_auth_requires_owner_and_separate_approver` |
| Over-limit and underfunded spend attempts | Valid authorization cannot bypass financial rules; existing explicit limit/balance tests |
| Unauthorized payment rejection | Unlisted signer cannot release reservation; `unapproved_signers_cannot_reject_or_release_reserved_funds` |
| Repeated execution / expired or rotated requests | Existing lifecycle, role-epoch and state fuzz tests |
| Hostile external token transfer | Exact vault and recipient balance checks and rollback; existing hostile-token tests |
| Cross-contract authorization | Root authorized target and arguments explicitly scoped by `MockAuthInvoke`; token-subinvocation and malicious custom-account tests remain a distinct follow-up |

## Executed mutation cases

Run `python3 scripts/check-mutations.py` with pinned Rust and Cargo.
This uses four isolated temporary workspaces with the same locked dependency
graph and a shared Cargo target cache. Each mutation changes the real
guard into a no-op, and **passes only if the selected Rust regression test
executes and fails**. Compilation failure, missing tests and undetected changes
all cause the mutation job to fail.

| Mutated guard | Must be killed by |
| --- | --- |
| Owner must differ from approver | `requires_an_independent_approver` |
| Per-payment amount limit | `rejects_payment_requests_above_the_allocation_limit` |
| Allowed-recipient membership | `rejects_payment_requests_to_recipients_outside_the_policy` |
| Unreserved spendable balance | `rejects_payment_requests_that_exceed_the_funded_balance` |

These selected mutations are **not exhaustive mutation coverage**.
Additional classes (quorum threshold arithmetic, nested invoker signatures,
role-epoch staleness, TTL expiration and token callbacks) require test expansion
and independent audit. Track those gaps under
[issue #30](https://github.com/Stellocation/Stelloc-Contracts/issues/30)
and [issue #31](https://github.com/Stellocation/Stelloc-Contracts/issues/31)
until distinct follow-up issues are filed.

**Release status:** CI evidence demonstrates only the tested cases. It is
not proof that unreviewed adversarial behavior is impossible; audit gate
and Testnet signer rehearsals are independent requirements.
