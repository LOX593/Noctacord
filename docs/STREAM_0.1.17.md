# Stream audio, controls and frame stalls — 0.1.17

## Audio

The screen picker enables audio by default and explicitly describes its scope. Windows process loopback captures the chosen window's process tree. Monitor sharing captures all processes except Rustcord and its children, excluding received call audio to prevent feedback. The microphone retains its separate voice path. Browser windows may share audio from other tabs in the same process tree; this is application capture, not tab isolation. Unsupported Windows versions report an error; the picker can start video with audio disabled.

Capture starts after Go Live connects and ends on stop, source replacement, call end or transport failure. It produces 48 kHz stereo float audio, encoded as 20 ms Opus frames at 128 kbit/s, without microphone VAD or noise suppression. Audio uses the existing Go Live transport encryption and DAVE path. Go Live announces the Soundshare speaking flag (`2`), including its initial SSRC announcement before capture begins. Quiet intervals send the five Opus silence packets, then stop speaking. Capture, PCM and transport queues are bounded.

Implementation follows the Windows process-loopback API, not endpoint loopback fallback. The activation parameter blob remains owned by the completion handler through timeout; its PROPVARIANT borrows that storage and must not free it with PropVariantClear. Activated interfaces remain within the COM MTA.

Sources: [Microsoft process loopback sample](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/), [ActivateAudioInterfaceAsync](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-activateaudiointerfaceasync), [Discord Soundshare and silence frames](https://github.com/discord/discord-api-docs/blob/main/developers/topics/voice-connections.mdx).

## Playback and menu

Each watched Go Live has a separate SSRC namespace and playback controls, so its audio cannot collide with the same user's microphone SSRC. Stream gain does not use the Voice VolumeBooster setting. The local menu has stop watching, mute, 0–200% volume, optional attenuation (0–100%) while a remote participant or the local microphone is speaking, popout, and Voice & Video settings. Controls are per watched stream for the current session. They are disabled for one's own stream, which is not locally monitored. The native popout reuses the same video and audio connection, supports the same menu, and keeps the stream alive when navigating away from the call page. Closing the popout does not disconnect the call.

## Video stalls

Previously the capture callback converted and painted the local preview before encoding. Its egui repaint request could wait for the UI lock, and encoding statistics also shared the preview's frame mutex. A heavy UI pass therefore stalled outgoing frames.

Screen preview conversion/repaint now runs on a separate worker with a single queued picture and a 200 ms age limit. Encoded-frame statistics have their own lock. Extra previews are dropped when the worker is behind, without dropping the corresponding outgoing encoded frame. Camera preview behavior is unchanged. Preview pixel requests retain the largest tile in the current root pass, so a small main-window tile cannot reduce an expanded popout's preview. The worker adds at most two retained I420 preview pictures (about 5.93 MiB at 1080p), plus a transient copy when the queue is full. Transmitted 1080p/60 limits remain unchanged.

This removes a demonstrated client-side stall; it is not a guarantee of 60 FPS under CPU/GPU saturation, high-resolution CPU downscaling, network congestion or packet loss. Hardware video encoding/decoding is not implemented.

## Checks

- Unit test holds the UI busy while screen encoding must complete independently.
- A real encoded Full HD frame is decoded as 1920×1080 while its local preview is smaller; expanding the preview restores native size.
- Mixer test uses the same user and numeric SSRC for voice and muted stream audio and compares actual decoded output with voice-only output.
- Stream gain/mute/duck isolation and signalling tests.
- Hardware audio test uses only a generated 880 Hz tone from a temporary Python process/window, captures through WASAPI, encodes and decodes real stereo Opus, then verifies capture stops. Initial result: 149 audio frames in three seconds, decoded peak 0.064. No live account or call is used.
- The release WGC benchmark includes a live local preview and repeated 100 ms UI stalls; results are recorded separately in `dist`.

Live Discord-to-Discord audio/video interoperability remains unverified. Tests do not establish the other client's received resolution, audio/video synchronisation or network smoothness.
