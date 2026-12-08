# Lexique speech assets v1

Immutable offline CPU speech resources for Windows 11 x64 and macOS arm64 / x64.
Each ZIP contains `speech/`, its runtime, Supertonic 3 models, Opus encoder,
inventory and third-party notices. Download the pack for your operating system
and architecture. In Lexique Lite, open Settings → Speech → Import local ZIP.
The application verifies the exact archive SHA-256 before extraction.

Model and voices remain subject to the included Supertonic OpenRAIL-M license,
including its Attachment A use restrictions. These restrictions must be passed
on when redistributing the models. Application source code is separately MIT.
Generated speech is machine synthesized. Preserve all attribution, license
texts and source materials distributed with the pack.

The macOS runtime must pass native device testing before a supported macOS
release is claimed. CI synthesis verifies CPU inference and Ogg Opus output;
it does not verify playback, system permissions or clean-machine installation.

This tag and its ZIP archives are never overwritten. The manifest can gain
additional platforms while preserving every published entry. A model or runtime
update requires a new asset tag and updated application checksums. Verify the adjacent `.sha256` file and
`speech-assets-manifest.json` before distributing these resources.
