## Context

The stage's umbrella (`mcp-server`) fixes the era table, the sealing rule of the security baseline and the test policy. This change adds the two questions the domain has and the machinery to ask them in both eras.

rmcp 3.12 has no call that works in both eras: a server request is refused on 2026-07-28, and an input-required result is refused on earlier revisions. The handler therefore branches on `ctx.protocol_version()` and builds on two rmcp pieces: `InputRequiredResult` with `InputRequest::Elicitation` for MRTR, and `Peer::create_elicitation` for the legacy request. Claude Code shows form-mode elicitation as a terminal dialog in both eras.

## Decisions

### Two flows, both form mode

URL mode stays unused: nothing in this domain happens outside the host.

- **ENU origin.** The form has `latitude` (number, -90 to 90, required), `longitude` (number, -180 to 180, required) and `height` (number, default 0), with a message saying that ENU offsets need an origin. Accepted content that does not parse or leaves the ranges is treated like a refusal: an `isError` result naming `origin`. rmcp's schema builder keeps the fields sorted by name, and the request passes through `serde_json::Value`, so a client receives them as `height`, `latitude`, `longitude`.
- **Deletion.** The form has one boolean, `confirm`, default false, and a message naming the place and its coordinates in words, the words `resources::place_coordinates` gives a listed place without a description. The place is read first, so an unknown id is an `isError` result naming it, with no question.
- **Outcomes.** Accepting the origin form continues the call with that origin; declining or canceling it ends in the `isError` result. Accepting the deletion form with `confirm` true deletes and returns the place; anything else answers without error, with `deleted: false` and the place as it is. The output of `delete_place` therefore changes from the place to `DeletePlaceOutput`, an object with `deleted` and `place`; its description says so, and the tool-listing snapshot changes with both.
- **Batches.** `convert_points` and `convert_file` ask before creating the job: before reading the file when the call names `enu` in `from` or `to`, and right after parsing it when only the file's columns reveal ENU. `convert_points` checks its points first, so a call that fails anyway asks nothing. A task is created only after the answer is in, as the Tasks extension requires MRTR rounds to finish first.

### One questioner, one origin helper

`elicitation::questioner::Questioner` is the single place that knows the eras. A route builds one per call from the shared `RequestStates` and a `Call`: the tool name, the arguments as sent, the protocol version, the client's capabilities, the retry's `requestState` and `inputResponses`, the `ClientAsker` and the call's cancellation token. `Call::new` reads them from rmcp's `RequestContext` and the `RequestState` and `InputResponses` extractors; it is the only part that needs a context, which a test cannot build, so the unit tests build a `Call` directly. `Questioner::ask` takes a `forms::Question` (the flow, the message and the schema) and returns `Asked`: `Accepted(content)`, `Declined`, `Canceled`, `InputRequired(result)` to hand back to the client, or `Unsupported`. The three conversion tools share `elicitation::origin::resolve_origin`, which returns the origin of the call, the answered one when the call gives none and a frame is ENU, or a `tools::Halt`. The origin flow is written once for three tools.

A tool that may ask ends with `Result<O, Halt>`: `Halt::Failure` is the `isError` result, `Halt::Question` the `input_required` one. `tools::asking_route` builds the routes of `convert_coordinates` and `delete_place`, whose handlers take the questioner after the service; `batch_route` gives it to the batch tools' `points_request` and `file_request`. The version check that tells the eras apart, `is_modern` at the crate root, also decides whether a batch answers with a task.

The legacy request goes through a small `ClientAsker` trait implemented over rmcp's `Peer`, so the flow logic is unit-tested against a mock of it and of `LocationService`. Like `NotificationTarget`, its method returns an owned future, so a mock can stand for a client that never answers; a request that fails counts as a cancel. The state codec is a concrete value, tested directly.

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

The route closures take rmcp's `RequestState` and `InputResponses` extractors and `RequestContext`, and hand the tool handlers the questioner built from them; the answer is the `ElicitResult` JSON the client sent under the key, and one that does not parse counts as missing.

### Request state

- **Codec.** rmcp's `RequestStateCodec`, wrapped by `elicitation::state::RequestStates`, which the composition root builds once and the handler clones share. `seal` seals the payload with `seal_with`, and `open` opens it with `open_json_with`, rejecting a state as `Invalid`, `Expired` or `OtherFlow`. The payload is a small struct naming the flow.
- **Binding.** The associated data is the tool name, a zero byte and the SHA-256 digest of the call's canonical JSON arguments (object keys sorted explicitly and compact, so the digest does not depend on a serde feature). The retry repeats the arguments, so it opens; any other call does not.
- **Expiry.** 10 minutes, the constant `STATE_TTL`, which the composition root passes to `RequestStates::new`; the tests pass a shorter one to reach an expired state.
- **Key.** `[request_state] key`, base64 of at least 32 bytes, when configured; otherwise 32 bytes from `getrandom` at startup. A key that does not decode or is too short stops the server at startup, naming `key`. With a per-process key, state from another process fails to open and the question is asked again.
- **Single use is not enforced.** Replaying a retry repeats an outcome that is safe to repeat: a conversion is pure, and deleting a deleted place answers that it does not exist.
- **Not secret.** The codec signs but does not encrypt; the payload holds only the flow name.

### Configuration

An optional `[request_state]` section with the one key `key`. The shipped files omit it, since a per-process key fits one process; the tests set a fixed key. The rule that unknown keys stop startup applies to the section. `Config::parse` decodes the key with the standard base64 alphabet through `RequestStateConfig::key_bytes`, and its error names `request_state.key` without echoing the value. `LocationMcpServer::new` takes the `RequestStates` as its last argument.

### Tests

- **Unit** (`tests/unit/elicitation`): sealing round trip and every rejection (tampered, expired, other arguments, other tool, other flow, other key); a digest independent of key order; the forms; the questioner in each era, for each outcome and for a canceled call; the origin and deletion flows against a mocked `ClientAsker` and `LocationService`; parsing of the configuration section.
- **Integration** (in-process transport, a mocked service, `tests/integration/elicitation/`):
	- 2026-07-28 (`modern.rs`): `call_tool_once` shows `input_required`; an accepted retry completes; a declined retry gives the refusal; a missing answer, and a state that is tampered, missing, expired or bound to other arguments or another tool, give a fresh `input_required`; the batch flow creates its task only after the answer, and `convert_file` asks before or after reading the file.
	- Legacy (`legacy.rs`): `elicitation/create` answered with accept, decline and cancel through the test client's `ClientHandler`, for each flow and for a batch.
	- A client without elicitation, and one with URL mode only, in each era.
	- Two binary processes over stdio: a state sealed by one is accepted by the other with the configured key, and asked again with generated keys.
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
