## 1. Prompts

- [ ] 1.1 Argument parsing and validation in `location-mcp-server` (the `prompts` module): frame, radius with its default, required arguments, place reads through `LocationService`; unit tests against a mocked service
- [ ] 1.2 Message builders for `convert-file`, `explore-place` and `compare-places`, with the embedded place resources; unit tests of each message
- [ ] 1.3 `PromptRouter` with three `PromptRoute`s, `list_prompts` and `get_prompt` delegating to it, error mapping, the `prompts` capability without `listChanged`, and the caching hints; unit tests

## 2. Completion

- [ ] 2.1 The `ref/prompt` branch of `complete`: frames, radius suggestions, and place ids through the matcher of `add-mcp-resources`; unit tests per argument
- [ ] 2.2 Path completion: candidates from `FileAccess`, extension filter, 3-level depth constant, relative-or-absolute path form, prefix filter, sort and 100 limit; unit tests against a mocked `FileAccess`

## 3. Integration tests

- [ ] 3.1 `tests/integration/prompts.rs`, both eras over the in-process transport: `prompts/list`, `prompts/get` for each prompt, the error cases
- [ ] 3.2 `completion/complete` for every prompt argument
- [ ] 3.3 insta snapshot of `prompts/list`

## 4. Verification

- [ ] 4.1 `scripts/test.sh` passes
- [ ] 4.2 `docs/development.md`: the prompts as Claude Code slash commands, for example `/location:convert-file samples/capitals.csv ecef`
