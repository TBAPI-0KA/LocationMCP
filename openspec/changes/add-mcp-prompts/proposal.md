## Why

Prompts turn the tools into ready-made requests a user can start from a host's slash menu: convert a file, explore the surroundings of a place, compare two places. Completing their arguments spares the user from typing ids and paths by hand.

## What Changes

- Three prompts: `convert-file`, `explore-place` and `compare-places`, with the same messages in both protocol eras.
- Argument completion: frames for `to`, radius suggestions for `radius`, place ids for the place arguments, and coordinate files under the allowlisted directories for `path`.
- The `prompts` capability, without `listChanged`, and caching hints for `prompts/list` on 2026-07-28.
- Errors of `prompts/get` for an unknown place, an invalid frame or radius, and an unreachable service.

## Impact

- New capability: `mcp-prompts`.
- `location-mcp-server` gains the prompt router and the completion of prompt arguments, which reuses the place matcher of `add-mcp-resources` and lists files through the `FileAccess` trait of `add-batch-conversions`.
- `docs/development.md` describes the prompts as Claude Code slash commands.
- No new dependency.
