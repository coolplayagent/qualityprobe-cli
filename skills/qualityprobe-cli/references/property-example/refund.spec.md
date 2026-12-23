# Refund requests

Amounts are positive whole units. A new key identifies a new request.
Retries always use the original key and amount. Each session starts empty.

## Decisions

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| REF-ALLOW | Refunds | Accept a new request for less than 100 units. |
| REF-LIMIT | Refunds | Reject a new request for 100 units or more. |

## Retrying valid requests

A submit completes before the caller can lose the reply. Replaying a request
means submitting it again in the same session, possibly after other requests.

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| REF-REPLY | Refunds | A retry of a valid request returns accepted, even if the caller lost the first reply. |
| REF-TOTAL | Refunds | After each valid submission, the posted total equals the sum of the amounts once per distinct key. |
