## 1. State and configuration

- [ ] 1.1 Add the rmcp features `elicitation` and `request-state` and the crates `sha2`, `base64` and `getrandom` to `mcp/Cargo.toml` and to the crates that use them
- [ ] 1.2 `elicitation/state.rs` in `location-mcp-server`: the sealer over `RequestStateCodec` with the flow payload, the tool and argument-digest binding, the 10-minute expiry and the canonical JSON digest; unit tests for the round trip and every rejection
- [ ] 1.3 `[request_state]` in the configuration of `location-mcp`: optional section, base64 key of at least 32 bytes, a per-process key otherwise; unit tests for an absent section, a valid key, an undecodable key, a short key and an unknown key; the fixed key in the integration test configuration; no change to the shipped `config/location-mcp.*.toml`

## 2. Questioner

- [ ] 2.1 `elicitation/forms.rs`: the origin and confirmation forms and their messages
- [ ] 2.2 `elicitation/questioner.rs`: era and capability branching, the `ClientAsker` trait over `Peer` (mockall under the `mocks` feature), and the MRTR `input_required` round with a fresh question on invalid state; unit tests against the mock for each era, each outcome and cancellation
- [ ] 2.3 `elicitation/origin.rs`: `resolve_origin`, shared by the three conversion tools; unit tests for accept, decline, cancel, out-of-range content and a client without elicitation

## 3. Tools

- [ ] 3.1 `convert_coordinates`: ask for the origin through `resolve_origin`; the handler takes the context, the state and the input responses
- [ ] 3.2 `convert_points` and `convert_file`: ask before creating the job, and before reading the file when the call names `enu` (right after parsing when only the file reveals ENU); an integration test that the task exists only after the answer
- [ ] 3.3 `delete_place`: read the place, ask, delete on confirmation; the output becomes `{deleted, place}`; unit tests against a mocked service for confirmed, declined, canceled, unknown id and no elicitation
- [ ] 3.4 Update the tool listing snapshot for the `delete_place` output schema

## 4. Integration tests

- [ ] 4.1 `tests/integration/elicitation_modern.rs`: input_required, accepted retry, declined retry, tampered state, expired state, other arguments, and a client without elicitation
- [ ] 4.2 `tests/integration/elicitation_legacy.rs`: `elicitation/create` answered with accept, decline and cancel for each flow, and a client without elicitation

## 5. Verification

- [ ] 5.1 `scripts/test.sh` passes
- [ ] 5.2 `docs/development.md`: the two questions, the `[request_state]` section, and how they look in Claude Code (a terminal dialog)
