# sakana-goal

A middleware plugin for Sakana Code that keeps your agent working across
turns until it meets the objective or reaches the turn limit.

- Plugin ID: `@fatelei/goal`
- Command: `/goal`

Try a goal with a concrete success criterion in the interactive CLI.

```text
/goal Fix the failing parser tests. Run the parser suite again after the last edit.
```

| Command | Behavior |
| --- | --- |
| `/goal <objective>` | Replace the previous goal and start work immediately. |
| `/goal` | Show the objective, phase, turns used and the last reply excerpt or completion evidence. |
| `/goal pause` | Pause without losing the objective or resetting the count. |
| `/goal resume` | Start another working turn for a paused goal. |
| `/goal clear` | Remove the goal from middleware state. Session history remains. |

A host `turn.cancel` event pauses active work. Session restore recovers the
saved state. An active goal applies to the next ordinary turn, including new
user input. Pause it before switching tasks. Restoring a session alone does
not initiate a model call.

Each working turn counts once, including cancelled turns. The default budget
is 10 turns per goal. Set a positive integer `parameters.max_turns` in
`manifest.toml` to change it. The host can reject a continuation earlier.
Once stopped, set a new goal to restart. This limit does not bound token
usage or model calls within a turn.

The model reports completion through `goal_done` with nonempty evidence.
The plugin does not independently verify that evidence. Review the results
before relying on them. Objectives and evidence are limited to 4096 bytes
each. The last reply excerpt contains up to 512 characters.

## Install or remove

Download `manifest.toml`, `goal.wasm` and `SHA256SUMS` from the same
[release](https://github.com/fatelei/sakana-goal/releases) or unpack the
`sakana-goal` artifact from a successful [workflow run](https://github.com/fatelei/sakana-goal/actions/workflows/ci.yml).
In the download directory, run `shasum -a 256 -c SHA256SUMS` on macOS or
`sha256sum -c SHA256SUMS` on Linux. Check the component with
`sakana module check manifest.toml`.

Copy only `manifest.toml` and `goal.wasm` into a new directory for this
plugin. Check for an existing installation first.

- macOS uses `~/Library/Application Support/ai.sakana.sakanacode/wasm_middleware/fatelei-goal/`.
- Linux uses `${XDG_CONFIG_HOME:-$HOME/.config}/ai.sakana.sakanacode/wasm_middleware/fatelei-goal/`.

Restart the CLI and check `sakana module list`. To uninstall, remove only
the corresponding `fatelei-goal/` directory above and restart the CLI.

## Build from source

Run from this repository with stable Rust and a native toolchain.

```sh
rustup target add wasm32-wasip1
cargo install cargo-component --version 0.21.1 --locked
cargo test --locked
cargo component build --release --locked
cp target/wasm32-wasip1/release/goal.wasm .
sakana module check manifest.toml
```

Cargo fetches the Rust SDK from Sakana Code. The unmodified
[`wit/middleware.wit`](https://github.com/SakanaAI/SakanaCode/blob/0e7eb834c003f705d4b7d379fbc8703b697c8925/core/wit/middleware/middleware.wit)
comes from the same Apache-2.0 licensed revision. Update both together.

## Releases

Pull requests and pushes to `main` run formatting, Clippy, unit tests and a
release build. Push a tag such as `v1.0.0` to publish. The workflow writes
the tag version into the packaged `manifest.toml` before generating checksums.
The development versions in the source tree stay unchanged.

To retry a failed release for an existing tag, choose **Actions → Build and
release → Run workflow** on `main` and enter the tag in `release_tag`. This
uses the current workflow to build the tagged source. Leave the field empty
for a build without publishing.

If the release already exists, the workflow keeps its notes and uploads
only missing assets. It stops before uploading if any existing asset of
the same name differs from the build. To retry after a workflow fix, start
a new run on `main`. Re-running an old job uses its original workflow.
