# AceCue

AceCue is a local-first macOS desktop AI interview assistant.

It listens to microphone or system audio, streams speech recognition results, asks a user-configured LLM for concise answer cues, and displays them in a floating overlay. Overlay privacy behavior depends on macOS and the screen sharing or recording software being used, so it must be tested in the user's own environment.

## Project Status

Current phase: **M4 release engineering**.

The core MVP pipeline is implemented:

- Tauri 2 + React + TypeScript desktop app.
- Microphone and ScreenCaptureKit system audio sources.
- Fun-ASR realtime transcription.
- DeepSeek streaming answer generation through an OpenAI-compatible client.
- Local macOS Keychain storage for provider keys.
- SQLCipher local encrypted history.
- Session history, transcript archive, answer archive, search, rename, delete, and markdown export.
- Onboarding, global shortcuts, overlay controls, and emergency hide.

This public branch intentionally excludes internal development documents under `docs/`.

## Privacy Model

- AceCue has no dedicated backend server.
- Users bring their own DashScope and DeepSeek API keys.
- API keys are stored in macOS Keychain.
- Transcript, answer, and interview configuration history are stored locally in a SQLCipher database.
- Audio is not saved by default.
- Markdown export is user-triggered and should be reviewed before sharing.

## Requirements

- macOS 13 or newer.
- Xcode Command Line Tools.
- Node.js 20 or newer.
- Rust stable toolchain.
- Tauri CLI 2.x, available through the local npm script.
- macOS permissions for microphone, screen/system audio capture, and global shortcuts where required.

## Development

Install dependencies:

```sh
npm install
```

Run the Tauri development app:

```sh
npm run tauri dev
```

Run a browser-only frontend preview:

```sh
npm run dev
```

Run verification:

```sh
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
git diff --check
```

## Unsigned macOS Builds

This branch includes a GitHub Actions workflow that builds unsigned macOS artifacts on GitHub-hosted macOS runners:

```text
.github/workflows/unsigned-macos-release.yml
```

The workflow runs on:

- manual `workflow_dispatch`
- pushes to the GitHub `main` branch
- tags matching `v*`

Artifacts are uploaded to the workflow run and are explicitly unsigned. They are not notarized and may require users to bypass macOS Gatekeeper warnings.

## Environment Variables

Provider keys should be configured through the app and stored in macOS Keychain. Do not commit `.env` files or real API keys.

Useful development overrides:

```sh
ACECUE_DASHSCOPE_API_KEY=
ACECUE_FUN_ASR_MODEL=fun-asr-realtime
ACECUE_FUN_ASR_REGION=cn-beijing
ACECUE_DEEPSEEK_API_KEY=
```

## License

AceCue is licensed under the GNU Affero General Public License v3.0 only.

See [LICENSE](LICENSE).
