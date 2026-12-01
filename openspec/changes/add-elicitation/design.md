## Context

The stage's umbrella (`mcp-server`) fixes the era table, the sealing rule of the security baseline and the test policy. This change adds the two questions the domain has and the machinery to ask them in both eras.

rmcp 3.12 has no call that works in both eras: a server request is refused on 2026-07-28, and an input-required result is refused on earlier revisions. The handler therefore branches on `ctx.protocol_version()` and builds on two rmcp pieces: `InputRequiredResult` with `InputRequest::Elicitation` for MRTR, and `Peer::create_elicitation` for the legacy request. Claude Code shows form-mode elicitation as a terminal dialog in both eras.

## Decisions

### Two flows, both form mode

URL mode stays unused: nothing in this domain happens outside the host.

- **ENU origin.** The form has `latitude` (number, -90 to 90, required), `longitude` (number, -180 to 180, required) and `height` (number, default 0), with a message saying that ENU offsets need an origin. Accepted content that does not parse or leaves the ranges is treated like a refusal: an `isError` result naming `origin`.
- **Deletion.** The form has one boolean, `confirm`, default false, and a message naming the place and its coordinates. The place is read first, so an unknown id is an `isError` result naming it, with no question.
- **Outcomes.** Accepting the origin form continues the call with that origin; declining or canceling it ends in the `isError` result. Accepting the deletion form with `confirm` true deletes and returns the place; anything else answers without error, with `deleted: false` and the place as it is. The output of `delete_place` therefore changes from the place to an object with `deleted` and `place`, and the tool-listing snapshot changes with it.
- **Batches.** `convert_points` and `convert_file` ask before creating the job: before reading the file when the call names `enu` in `from` or `to`, and right after parsing it when only the file's columns reveal ENU. A task is created only after the answer is in, as the Tasks extension requires MRTR rounds to finish first.

### One questioner, one origin helper

`elicitation::Questioner` is the single place that knows the eras. It takes the call's context, the tool name, the arguments, a flow and a form, and returns an answer (`Accepted(content)`, `Declined`, `Canceled`), a response to hand back to the client (`input_required`), or `Unsupported`. The three conversion tools share `elicitation::resolve_origin`, which turns an absent `origin` into an `Llh` or a result. The origin flow is written once for three tools.

The legacy request goes through a small `ClientAsker` trait implemented over rmcp's `Peer`, so the flow logic is unit-tested against a mock of it and of `LocationService`. The state codec is a concrete value, tested directly.

### Era and capability

The era is `ctx.protocol_version()`: 2026-07-28 or later is modern. A client can be asked when it declares `elicitation` with form mode (`{}` or `form`); a URL-only client counts as lacking it. The declaration comes from `ctx.client_capabilities()`, which reads the per-request `_meta` on 2026-07-28 and the initialize handshake otherwise.

| Client | ENU origin missing | `delete_place` |
|---|---|---|
| 2026-07-28, elicitation | `input_required`, one `elicitation/create` request | `input_required`, one `elicitation/create` request |
| Earlier, elicitation | `elicitation/create` during the call | `elicitation/create` during the call |
| No elicitation | `isError` naming `origin`, as before this change | Deletes without asking; the host's tool approval and the destructive annotation stand in |

On the legacy path the call waits for the answer and honors `ctx.ct`: a canceled call changes nothing.

### The MRTR round trip

The first call answers `input_required` with the request under a fixed key (`origin` or `confirm`) and a sealed `requestState`. The retry carries `inputResponses` and the echoed `requestState`. The handler opens the state first and reads the response only when the state is valid. A retry whose state is missing, tampered with, expired, of another flow, or bound to other arguments gets a fresh `input_required`, not an error: the client is asked again. A valid state with no response for the key does the same.

The tool handlers take rmcp's `RequestState` and `InputResponses` extractors and `RequestContext`; the answer is the `ElicitResult` JSON the client sent under the key.

### Request state

- **Codec.** rmcp's `RequestStateCodec` with `seal_json_with` and `open_json_with`. The payload is a small struct naming the flow.
- **Binding.** The associated data is the tool name, a zero byte and the SHA-256 digest of the call's canonical JSON arguments (object keys sorted explicitly and compact, so the digest does not depend on a serde feature). The retry repeats the arguments, so it opens; any other call does not.
- **Expiry.** 10 minutes, a constant.
- **Key.** `[request_state] key`, base64 of at least 32 bytes, when configured; otherwise 32 bytes from `getrandom` at startup. A key that does not decode or is too short stops the server at startup, naming `key`. With a per-process key, state from another process fails to open and the question is asked again.
- **Single use is not enforced.** Replaying a retry repeats an outcome that is safe to repeat: a conversion is pure, and deleting a deleted place answers that it does not exist.
- **Not secret.** The codec signs but does not encrypt; the payload holds only the flow name.

### Configuration

An optional `[request_state]` section with the one key `key`. The shipped files omit it, since a per-process key fits one process; the tests set a fixed key. The rule that unknown keys stop startup applies to the section.

### Tests

- **Unit** (`tests/unit/elicitation`): sealing round trip and every rejection (tampered, expired, other arguments, other tool, other flow); a digest independent of key order; the origin and deletion flows against a mocked `ClientAsker` and `LocationService`; parsing of the configuration section.
- **Integration** (in-process transport, a fake service):
	- 2026-07-28: `call_tool_once` shows `input_required`; an accepted retry completes; a declined retry gives the refusal; tampered state gives a fresh `input_required`; the batch flow creates its task only after the answer.
	- Legacy: `elicitation/create` answered with accept, decline and cancel through the test client's `ClientHandler`.
	- A client without elicitation, in each era.
- **Snapshot:** the tool listing, updated for `delete_place`.

## Dependencies

| Crate | Why |
|---|---|
| `rmcp` feature `elicitation` | `Peer::create_elicitation`, `ElicitRequestParams` and the form schema builders |
| `rmcp` feature `request-state` | `RequestStateCodec`, the HMAC-SHA256 sealing of `requestState` |
| `sha2` | SHA-256 digest of the canonical arguments, bound into the state |
| `base64` | Decoding the configured key in `location-mcp`; rmcp's own `base64` feature serves rmcp internally and is not relied on |
| `getrandom` | The per-process key when none is configured |

## Risks

- [A host that never retries an `input_required` result leaves the call unfinished] → the specification does not guarantee the retry; nothing has changed on the server when it does not come.
- [A legacy client never answers the request] → the call honors cancellation and the host's request timeout; nothing has changed before the answer.
- [A per-process key invalidates state across a restart] → the user is asked again; a configured key keeps state across restarts.
- [Replayed state repeats an outcome] → only outcomes that are safe to repeat sit behind a question; see Request state.
