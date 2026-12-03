## 1. Crate

- [ ] 1.1 `mcp/crates/location-demo` with its library, its binary and its `mocks` feature, a member of the workspace; rmcp's client features and `rustyline`; `config/location-demo.local.toml`
- [ ] 1.2 `cli.rs` and `config.rs`; unit tests of the configuration

## 2. Connection

- [ ] 2.1 `client.rs`: `DemoClient` with the capabilities of each era, questions to `User`, roots, progress and log messages to `Terminal`; unit tests of the capabilities
- [ ] 2.2 `connection.rs`: `Connection` and `RmcpConnection` over the child process and Streamable HTTP in each era, the server's stderr kept, and the banner

## 3. Commands

- [ ] 3.1 `commands.rs`; unit tests of the parsing
- [ ] 3.2 `render.rs`; unit tests for each content kind, listing, completion and the banner
- [ ] 3.3 `session.rs`: commands to requests, `input_required` rounds, errors; unit tests against mocked `Connection`, `User` and `Terminal`
- [ ] 3.4 `terminal.rs` with `LineEditor`, `repl.rs` and `main.rs`

## 4. Questions

- [ ] 4.1 `questions.rs`: `TerminalUser` for forms and sampling replies; unit tests of the field input and against a mocked `Terminal`

## 5. Build and documentation

- [ ] 5.1 `scripts/build.sh` builds and packages the demo host; `stack_deploy_package_is_clean` checks for it
- [ ] 5.2 `docs/demo-host.md`: starting the host, the configuration, the commands, the questions, and what each era shows; `docs/development.md`: the crate in the layout, the deploy package, the tests; `openspec/project.md`: the demo host's crate in the layout

## 6. Verify

- [ ] 6.1 `scripts/test.sh` passes
- [ ] 6.2 By hand against the stack, over each transport in each era: every command, a question in each era, and on 2025-11-25 sampling, roots and log messages
