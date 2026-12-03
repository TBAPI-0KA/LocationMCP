## 1. Target

- [ ] 1.1 The `e2e` test target of `location-demo` with `test = false`; the targets from `config/location-demo.local.toml`; the scripted `User`, the recording `Terminal`, the per-target macro, unique names and deadlines

## 2. Scenarios

- [ ] 2.1 `connection`, `tools`, `places`, `questions`
- [ ] 2.2 `resources`, `prompts`, `map_view`, `files`
- [ ] 2.3 `batches`, `cancellation`, `changes`
- [ ] 2.4 `legacy` and `binary`
- [ ] 2.5 Each scenario seen failing once against a broken expectation

## 3. End-to-end group

- [ ] 3.1 `scripts/lib/test-stack.sh`: the MCP tests after the build, as one check; the five curl requests and their helpers removed
- [ ] 3.2 `docs/development.md`: the end-to-end group's steps and what the MCP tests cover

## 4. Verify

- [ ] 4.1 `scripts/test.sh` passes, the end-to-end group included, with the stack down before the run and again with it up
