# Capptivo NV

Personal fork of [SECHAK-AG/capptivo](https://github.com/SECHAK-AG/capptivo), under the original MIT license. Based on upstream commit `1fdf906`, which includes the still-screen timeline repair from [PR 41](https://github.com/SECHAK-AG/capptivo/pull/41).

The upstream 1.0.3 installer predates that repair. A live timer can continue while long still stretches disappear from the encoded video. The old audio mux then truncates the microphone to the short video and deletes its full-length PCM source.

This fork keeps the upstream timeline repair and adds:

- Independent verification of the saved video and audio stream durations against the recording clock. A mismatch is a persistent recording error, and `recording-check.json` records the result.
- Original `mic.pcm` and `system.pcm` files stay in the project with sample-format descriptors. Audio muxing no longer truncates the longer track to the shorter video.
- Partial projects retain their cursor track and metadata even when verification or encoding fails.
- A requested microphone that cannot start prevents recording instead of silently recording without it.
- A separate app identity, `com.niclasvestlund.capptivo`, so the original app and its projects remain available. Upstream automatic updates are disabled for this identity.

Raw PCM uses uncompressed storage: 48 kHz mono float32 is about 11.5 MB per minute. Project deletion also deletes these backups. Two files on one disk do not protect against disk failure.

## Build

The `Capptivo NV macOS` workflow tests and builds Apple Silicon on GitHub's standard macOS runner. Download the app artifact for the checked commit. The app is ad-hoc signed, not Apple-notarized.

For a local build with the repository's Node, pnpm and Rust versions:

```sh
corepack pnpm install --frozen-lockfile
corepack pnpm tauri build --config .github/tauri.fork.conf.json
```

## Recovery

Read the matching `.pcm.json` descriptor before converting audio. For a 48 kHz mono `mic.pcm`:

```sh
ffmpeg -f f32le -ar 48000 -ac 1 -i mic.pcm -c:a pcm_f32le microphone-recovered.wav
```

Keep original files during recovery. Previously deleted PCM files cannot be recreated by installing this fork.

## Acceptance

Before relying on this build, record for at least ten minutes on the real Mac, including still stretches longer than five seconds, screen motion, and microphone audio. Check the raw MP4, the editor, an export, and the independent backup. The automated synthetic tests do not establish reliability of the Mac, dock, or physical microphone.
