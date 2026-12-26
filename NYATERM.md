# NyaTerm fork notes

## Early activation session notifications (2026-11-27)

Capability exchange and connection finalization retain decoded Save Session Info
notifications in arrival order until activation succeeds. The connector limits
the buffer to 64 messages and one MiB, clears it on failure or redirection, and
redacts its debug output. The session processor shares the live notification
conversion with the client handoff, preserving session IDs, login completion,
login errors and auto-reconnect cookies on initial activation and reactivation.
Reconnect confirmation also consumes notifications received before the active
loop starts. Early Control accepts only server Cooperate and Granted Control,
using the same advisory field checks as connection finalization.

Validation: Linux x86_64, Rust 1.94.1; all 3039 core integration tests passed
(2 ignored), including 45 activation tests. All 64 client library tests passed
with `rustls,clipboard,udp,rdpdr`; a duplex transport regression exercises early
notification delivery, reconnect confirmation, cookie retention and reactivation
without further server traffic. Focused connector/session/client Clippy passes
with existing workspace MSRV and client warnings. Real GNOME, xrdp and Windows
RDS interoperability was not exercised.

## SSPI acceptor configuration constructors (2026-11-27)

The acceptor and its SPNEGO fixture use `NegotiateConfig::new` with the same
protocol, package list and client name. The pinned SSPI configuration is
non-exhaustive, so struct literals prevented the connector regression suite
from compiling.

Validation: Linux x86_64, Rust 1.94.1; the core connection activation test group
compiled and passed (42 tests).

## Desktop damage coalescing (2026-11-26)

Boundary-aware desktop output merges touching or overlapping dirty rectangles
before reading pixels from the decoded image. Sparse regions remain separate;
more than 64 regions or at least 60% desktop coverage uses a full update. Packed
regions are split into at most 128 MiB horizontal stripes so downstream framing
retains space for metadata without requiring a second helper-owned framebuffer.
Legacy dirty-output callers retain their prior region and notification behavior.

Validation: Linux x86_64, Rust 1.94.1; all 63 client library tests passed with
`rustls,clipboard,udp,rdpdr`, as did package check and Clippy. Regression tests
cover adjacent merging, sparse delivery, the coverage and region-count limits,
validation after full promotion, and gap-free splitting of an 8192-square update.
The server-driven active-loop wiring and Windows rendering remain untested.
Broader checks expose existing issues outside these patches: viewer check stops
at the SSPI `NegotiateConfig` literal in `ironrdp-mstsgu/src/http_auth.rs`, and
workspace formatting reports `ironrdp-rdpdr-native/src/windows/file.rs`.

## Ordered desktop submissions (2026-11-26)

The opt-in `RdpClient::with_desktop_update_boundaries()` delivers lossless dirty
regions followed by `RdpOutputEvent::DesktopUpdateComplete`, including requested
full refreshes. This lets an isolated consumer compose every rectangle before
publishing a submission. Existing full-image and dirty-region callers receive no
new notifications. A submission is an active-stage update, not a guarantee of a
server frame boundary on the legacy bitmap path. Cancellation interrupts bounded
output backpressure without sending a completion for an unfinished submission.

Validation: Linux x86_64, Rust 1.94.1; client library tests with
`rustls,clipboard,udp,rdpdr` cover output ordering, opt-out compatibility and
cancellation. No real server or Windows native execution was exercised.

## Upstream synchronization (2026-11-25)

- Upstream base: `325dcd6e80ac8d28df3fe2700ab4e2cb85d247b0` (Devolutions/IronRDP, master).
- Previous published head: `c5836c6f87bbe2728e22108dfe3c55cdd4bd608a`.
- Preserved remote backup: `backup/nyaterm-20261125-c5836c6f`.

Retain the complete client/connector patch series and the prior published merge tree. Preserve upstream graceful shutdown with full-frame resynchronization. Use current SSPI constructors without changing authentication defaults, retaining stable RSA/Picky dependencies. Update RDPDR fixtures for the required empty initial announcement and the upstream 8-bit filesystem device-name encoding.

Linux x86_64, Rust 1.99.1: client check and all 55 client library tests passed with rustls, clipboard, UDP and RDPDR. Independent integration review found no lost patches or merge resolutions. Real RDP servers and Windows/macOS were not exercised.

## Current upstream sync (2026-11-14)

- Upstream base: `aa969ce6a7970cf5ec51d81228de6d5527255c3e` (`https://github.com/Devolutions/IronRDP`, `master`).
- Previous published revision: `a15d5faa54192ad0eb2a1f9f4c9d8e1f06295970`.
- Preserved backup: `backup/nyaterm-20261114`; branch: `nyaterm`.

Retain all NyaTerm client/connector patches while rebasing onto upstream.
Align optional TLS/gateway and test Picky dependencies to rc29. Pin SSPI to
`df7ce588457cad66e6f3d0a46b3e35a86eec281b` and share the Picky/ASN.1 patch
set at `1977c9f86465e63966b69e4e6368064a33d32c8f` so the consumer can use
stable RSA alongside current russh without losing SSH hardening.

Windows x64, Rust 1.99.1: 30 client library tests passed with rustls,
clipboard and UDP. The same feature combination passed check against the
published SSPI/Picky Git revisions. Connector, acceptor and VMConnect package checks also passed. Combined NyaTerm workspace check passed.
Real RDP/NLA servers, macOS and Linux native execution remain untested.

Earlier dated sections below describe historical revisions and validation.


This branch carries [NyaTerm](https://github.com/nyakang/nyaterm)'s local changes
to `ironrdp-client` and `ironrdp-connector` on top of an unmodified upstream base.

- Fork: <https://github.com/nyakang/IronRDP>
- Upstream: <https://github.com/Devolutions/IronRDP>
- Base revision: `37ce7d1b6957b9901edfc511aedba8e8d548cb55` (fixed upstream target, 2026-11-03)
- Branch: `nyaterm`
- Crates touched: `crates/ironrdp-client`, `crates/ironrdp-connector`,
  `crates/ironrdp-acceptor`, `crates/ironrdp-vmconnect`, `crates/ironrdp-mstsgu`,
  `crates/ironrdp`, and `ffi`.

NyaTerm consumes both through `[patch.crates-io]`.
This base includes breaking crate releases, including connector 0.12, input 0.9, PDU 0.11, SVC 0.10 and clipboard 0.9.
Consumers must align their direct dependency requirements before changing their pinned revision; updating only the git revision can leave old registry crates in the graph.

## Patches

1. `feat(client): request a full desktop update on demand` — upstream now owns
   `DesktopUpdate` delivery and `RdpClient::with_desktop_updates()`. NyaTerm keeps
   only `RdpInputEvent::RequestFullFrame`, which emits a full-frame
   `DesktopUpdate` through the same ordered output channel for resynchronisation.
2. `refactor(connector): drop the picky dependency and the smart-card path` —
   removes an unused-feature dependency whose defaults pin a prerelease
   `aes-gcm`, and whose `=7.0.0-rc.25` pin also conflicts outright with the
   `=7.0.0-rc.27` that `sspi` pins. **Deliberately drops smart-card
   authentication and redirection**; username/password NLA is unaffected.
   Connector-only certificate parsing dependencies and helpers are also removed because the disabled credential path was their only caller.
3. `feat(client): support authenticated loopback TCP routes` — direct TCP may
   connect through a validated loopback relay and send a bounded authentication
   preamble while retaining the original destination for TLS and CredSSP
   identity. UDP is disabled for relayed connections because the relay contract
   covers TCP only.
4. `build: consume SSPI 0.23.1` — all direct SSPI dependencies use 0.23.1, gateway
   picky resolves at rc.27, and fallible `TsRequest::buffer_len` calls propagate
   encoding errors in connector, acceptor, and VMConnect paths.

## Not carried here

Five patches were dropped when this series was rebased from `11a0810c`
(the 0.1.0 / 0.10.0 release commit) onto `master`, 264 commits later, because
upstream now covers what they did:

- `feat(client): report an unsupported resize instead of reconnecting` —
  upstream added `RdpOutputEvent::DisplayResizeFallback(reason)` with three
  reasons, so the reconnect is no longer silent. It still reconnects, which is
  now deliberate: `#271` (the auto-reconnect cookie) is implemented, and the
  resize path explicitly clears the cookie so the fallback establishes a fresh
  session. NyaTerm reports the same `DynamicResizeUnavailable` capability from
  that event instead.
- `feat(client): add a certificate decision hook before CredSSP` — upstream's
  `fix(tls): make certificate validation explicit (#1520)` added
  `CertificateValidation` plus `CertificateValidationCallback`, and
  `feat(mstsgu): apply certificate validation to gateways (#1775)` and
  `fix(rdpeudp)!: thread server_cert_verifier through MultitransportBootstrap`
  extended it to the gateway and multitransport paths the NyaTerm hook never
  reached. Upstream's callback fires only when the platform trust store rejects
  the chain, which for RDP is the common case, and it receives the leaf DER
  rather than a parsed certificate.
- `fix(client): rebuild the FastPath bulk decompressor after reactivation` —
  fixed upstream, and better: `#1474`, `#1255` and `#1518` moved the
  decompressor onto `ActiveStage` and preserve its *history* across
  reactivation, where this patch allocated a fresh one.
- `feat(client): add a builder toggle for audio playback` — upstream forces
  `enable_audio_playback = false` at connect time when the `sound` feature is
  off (`rdp.rs`, `#[cfg(not(feature = "sound"))]`), which is where NyaTerm needs
  it, and adds `with_sound`/`with_audio_mode` for callers that do build sound.
- `fix(connector): remove a stale single_use_lifetimes expectation` — upstream
  keeps the `#[expect]`, and it is a lint-only difference: NyaTerm consumes these
  crates as a git dependency, so cargo caps their lints, and this branch's CI
  does not use `-D warnings`.

## Removed local graphics API

The 2026-09-22 merge drops the fork-only `DesktopReset`, `ImageRegion`,
`ConfigBuilder::with_dirty_region_updates`, and its duplicate framebuffer state.
Upstream's `DesktopUpdate` carries the framebuffer extent and inclusive changed
region, and sends a full update whenever the extent changes.

## Validation

On Windows 11, with the toolchain `rust-toolchain.toml` pins (1.94.1):

```sh
cargo check -p ironrdp-client --features rustls            # clean
cargo check -p ironrdp-client --features rustls,clipboard  # clean
cargo check -p ironrdp-connector                           # clean
cargo check -p ironrdp-acceptor                            # clean
cargo check -p ironrdp-vmconnect                           # clean
cargo test -p ironrdp-connector                            # clean
cargo clippy -p ironrdp-client --features rustls           # no new warnings vs base
```

The merge conflict was limited to `crates/ironrdp-client/src/rdp.rs`. The
resolution retained upstream input batching, keepalive, UDP `ConnectOutput`, and
desktop-damage coalescing while reapplying the relay and full-frame request.

Both client feature sets are checked because `warn` is imported only under
`clipboard` while some always-compiled code uses it.

A real RDP session against a Windows host — connect, resize, clipboard, and
certificate prompt — is not covered by any of the above and remains a manual step.


## Authenticated loopback route for remote-desktop network parity

`ConfigBuilder::with_direct_tcp_proxy` redirects only the direct TCP connection,
then sends a bounded authentication preamble. The original destination continues
to drive TLS and CredSSP identity; the relay address is never substituted there.
Only loopback endpoints are accepted. Authentication bytes are omitted from Debug.
This patch is based on c44dcc77, which also merges upstream gateway authentication
8649c7c6 after NyaTerm's previously pinned 75d9a3b3.
Validation: Windows client build with rustls + clipboard; focused identity test.

## 2026-10-01 upstream merge

Merged upstream master without content conflicts. NyaTerm full-frame
resynchronisation, loopback relay routing and authentication policy remain.
Windows validation passed: `cargo check -p ironrdp-client --features rustls`,
`cargo check -p ironrdp-client --features rustls,clipboard`,
`cargo check -p ironrdp-connector -p ironrdp-acceptor -p ironrdp-vmconnect`,
and `cargo test -p ironrdp-connector`. The consumer's SSPI fork is validated
separately and selected by NyaTerm's workspace patch.

## 2026-10-13 upstream rebase

Upstream `master` is fixed at `e4143f26306a6639a889d80c1c484ca69c365a8f`.
Previous published NyaTerm head: `e6cae7c73bbaf093af96bd985e36261efc706038`.
The previous branch is retained locally as `backup/nyaterm-20261013`.

The effective old-base-to-fork tree (including merge-only resolutions) was
reconstructed byte-for-byte as separate concern commits before rebasing.
Old upstream merge history was flattened; no functional net change was discarded
except the explicitly documented upstream replacements below. The concern
commits and subsequent compatibility fixes remain separate.

| Concern | Reconstructed commit on old base |
| --- | --- |
| SSPI compatibility | `fe6c657b3047a32fe486f6fbcb7f26906fd5d382` |
| authenticated loopback routes | `2977e2bb25835691740ac1b52d231c9ee626e2a0` |
| full-frame resynchronisation | `b7e25584cbc62a90762dcf751edb37fdc5dfd0fb` |
| disabled smart-card authentication | `fd07a0978ea26af8a61c40f420472d205b96da05` |
| fork validation | `2ddbf9a8ea1cb818eb2203a03e8a2f810a35b50c` |
| fork documentation | `b33a5ae8f4714a918020a55473c490ae4872e8b1` |

Replay commits before this documentation update:

- `531bfa28b1b5ba92ecc4db7355759d572241c253` build(fork): preserve SSPI compatibility
- `29ad95f16518bea56bd67b0277e04e7437981430` feat(fork): preserve authenticated loopback routes
- `600b266276db156e335351825b74af84be50de7e` feat(fork): preserve full-frame resynchronisation
- `c7f76e8507b4c86ab00856ec7da90db916561e5e` feat(fork): preserve disabled smart-card authentication
- `6b4ad477e1ef0bc40f76eb60e4476d118d629095` ci(fork): preserve fork validation
- `1714064abb461ce6be31cd6c51ad144d76355f26` docs(fork): preserve fork documentation
- `027eecece68976d4734ce3736d68ba9c97a23e9e` build(deps): align standalone authentication with SSPI 0.23
- `bf99e9d47222bb2dd5d01ce4b8e12a05fec6916e` ci(client): run full-frame and destination identity regressions

All direct SSPI requirements now accept 0.23. The standalone workspace patches
SSPI to nyakang/sspi-rs revision d2b04e63ca9a72f2a70b456186e2472b27f0d45d,
matching NyaTerm's consumer patch and avoiding the yanked/missing GSS API baseline.
Fallible CredSSP writes, deliberate smart-card exclusion, full-frame requests,
validated authenticated loopback routing, original TLS/CredSSP target identity
and TCP-only relay policy remain in their individual patches.

Windows standalone published-SSPI checks passed: client with rustls+clipboard,
connector/acceptor/VMConnect, and 19 client library tests including full-frame
coverage and loopback proxy original-server identity. The client also checked
with rustls alone under local source overrides. Connector test target compiled
but contains no enabled tests; the client library suite provides actual regression
execution and has been added to fork CI. Client clippy passed with baseline
warnings (MSRV mismatch plus std/core import style); scoped fmt passed.


Validation is on Windows; native macOS/Linux checks are delegated to the
branch workflow. Interactive GUI/file-drop and real-server authentication
checks were not performed by this update. Their outcomes must not be inferred
from scripted peers or compile checks.

## 2026-10-20 upstream rebase

Fixed upstream master: `aed5ce8ba225c6d2b17ab39b0d12b3fc65e565bd`.
Previous published head: `56dd8686723423f2a570598ed66d2df6fd90f547`.
Original branch is retained locally as `backup/nyaterm-20261020`.

Upstream #2080 (`build(connector)!: update sspi to 0.23 and picky to rc.26`)
now supplies the old SSPI version and fallible CredSSP length compatibility.
Drop the redundant `531bfa28` patch, retaining upstream's error propagation.
Keep the NyaTerm SSPI git source override, username/password-only connector,
authenticated loopback routes, original TLS/CredSSP destination, TCP-only relay
policy and full-frame resynchronisation. The standalone lock removes the now
unused connector-to-picky edge without refreshing unrelated packages.

Windows validation passed with the pinned 1.94.1 toolchain:
- client checks with rustls and with rustls+clipboard;
- connector, acceptor and VMConnect checks;
- all 19 client library regressions, including full-frame and original target;
- client library Clippy (existing upstream warnings) and scoped formatting.
Real RDP/NLA, clipboard and relay server interoperability was not run locally.
The branch workflow verifies Linux after publication.

## 2026-10-27 upstream base

Upstream `master` is `3ca12ee63687980ace30cd6ed59c2ab4f57cf157`, 90 commits beyond the previous base.
The previously published NyaTerm head is `1bc71d95c6414d5603792cb6cf8913e903205a33`.
The nine fork commits remain separate concerns on the new base.

The direct TCP route uses upstream's connection timeout and redirection implementation for ordinary connections.
A configured loopback relay takes precedence over direct destination selection, receives the bounded authentication preamble before any RDP negotiation, and does not fall back to a direct connection on failure.
The original destination still supplies the TLS/CredSSP identity, and relayed connections remain TCP-only.

The connector keeps upstream's PDU 0.10 requirement and new Entra JSON support while rejecting smart-card credentials before CredSSP setup.
Unused smart-card certificate helpers and their three direct picky dependencies are removed instead of suppressing their warnings.
The SSPI source override is retained; the obsolete Diplomat source override is not restored because upstream now uses its updated published bindings generator.
No certificate validation or authentication fallback policy is relaxed.

Upstream includes the Progressive per-surface tile-state fix (#2117).
Its presence does not establish real-server graphics interoperability or enable RDPEGFX in NyaTerm.

Windows validation uses the pinned Rust 1.94.1 toolchain:

| Command | Result |
| --- | --- |
| `cargo check -p ironrdp-client --features rustls,clipboard` | Passed. |
| `cargo check -p ironrdp-client --features rustls --locked` | Passed. |
| `cargo check -p ironrdp-connector -p ironrdp-acceptor -p ironrdp-vmconnect --locked` | Passed. |
| `cargo check -p ironrdp-client --features rustls,clipboard,udp --locked` | Passed. |
| `cargo test -p ironrdp-client --features rustls,clipboard --lib --locked` | All 27 tests passed, including full-frame coverage, target identity and relay authentication ordering. |
| `cargo test -p ironrdp-connector --locked` | Passed; no test target is enabled by this command. |
| `cargo clippy -p ironrdp-client --features rustls,clipboard --lib --locked` | Passed with the existing workspace MSRV mismatch warning. |
| `cargo fmt --all -- --check` | Passed; stable rustfmt warns about the workspace's nightly-only import settings. |
| `cargo tree -p ironrdp-connector --edges normal --locked` | Resolved without lockfile changes. |

The three removed direct dependencies are picky, picky-asn1-der and picky-asn1-x509; other authentication crates still require them transitively.
The lockfile keeps upstream's package set and the existing SSPI/winscard git source override with its picky-krb 0.13 requirement.
No unrelated package refresh is included.
Branch CI also checks the UDP-enabled client so relay policy remains compiled under that feature.

Real Windows RDP/NLA, clipboard, relay-server interoperability, and Linux/macOS execution were not tested locally.
The complete upstream workspace, FFI, web and optional media feature suites were not run by this focused fork update.

### Embedding policy during server redirection

The configured certificate callback remains authoritative when a redirecting server supplies a target certificate.
A matching hint cannot bypass NyaTerm's saved-host checks or user rejection.
Clients without a callback retain upstream's target-certificate handling.

An authenticated loopback route rejects server redirection before changing the destination or credentials.
The embedder's relay is bound to its original target and cannot route to a server-selected replacement.
Ordinary direct connections retain upstream's redirection support.

Windows client validation passed with rustls alone and rustls+clipboard+udp, and all 29 rustls+clipboard library tests passed.
The two new regressions reproduced callback rejection being overridden and relay target identity changing before the fixes.
Client Clippy and workspace formatting passed with the existing MSRV/nightly-format-setting warnings.
GitHub Actions is disabled for this fork: workflow dispatch returns HTTP 422, so no Linux CI result is available for this revision.


## 2026-11-03 fixed upstream synchronization

Rebase the concern-separated patch series from published
`b10cd243bc9442a07fcd776568a5fdaf1c64492f` onto
`37ce7d1b6957b9901edfc511aedba8e8d548cb55`.
Keep full-frame requests, authenticated loopback preambles, original TLS/CredSSP
identity, authoritative certificate callbacks and rejection of relay redirects.
Smart-card paths remain excluded. SSPI 0.23.1 is pinned to
`582bd37e355d710a0888faded5f4f6da4667c3c8`, with picky rc.27.
No helper IPC or persistence contract changes.

Windows checks passed for rustls, rustls+clipboard and rustls+clipboard+udp,
and for connector, acceptor and VMConnect. Explicit client `--lib` tests
passed all 30 regressions on Windows and WSL Linux. Scoped client Clippy
passed with an upstream unused-self warning; workspace formatting passed.
Independent review found no new defect in the production policy delta.
NyaTerm's transport, helpers, remote-desktop tests and workspace check passed
using these local sources before publication.

GitHub Actions remains disabled; repository settings were not changed.
Real RDP/NLA, relay and clipboard servers, Windows Native RDP interaction,
macOS, FFI, web and optional media suites were not verified.

The old standalone SSPI 0.23 manifest/lock upgrade commit is superseded by
this upstream baseline's SSPI 0.23.1 and picky rc.27 manifests. Its fork source
override remains, updated in a separate dependency-pin commit.

## Target-specific server redirection preparation

The client accepts an optional cancellable redirection handler before opening the
next connection. It supplies the TLS target identity separately from ordered network
addresses and applies the returned loopback relay only after successful preparation.
An existing relay cannot fall back to direct TCP; callers without a handler retain
the original relay-redirection rejection. Original connection configuration survives
preparation failure. Routing tokens, credentials and session metadata are redacted
from Server Redirection PDU debug output.

Validation: `cargo test -p ironrdp-testsuite-extra --test integration_tests_extra
client::redirection` passed eight tests covering independent target identity, new
loopback relay selection and authentication, no original-relay reuse, cancellation,
failed preparation, invalid routes, legacy rejection and debug redaction. The NyaTerm
helper integration passed 91 unit tests and 12 process lifecycle tests against these
sources; its protocol suite passed 39 tests. Real RDS Broker, GNOME and xrdp servers
were not available for interoperability testing. Touched files pass formatting;
workspace formatting reports pre-existing wrapping in RDPDR Windows file handling.

The separate gateway prerequisite uses `NegotiateConfig::new` for the pinned SSPI
non-exhaustive configuration, preserving package selection. Validation:
`cargo check -p ironrdp-mstsgu --features rustls` passed.

## GNOME / FreeRDP enhanced redirection header compatibility

FreeRDP writes enhanced server redirection through its ordinary Share Control
header writer, setting the version bits to `0x10` rather than the zero required
by MS-RDPBCGR 2.2.13.3.1. Accept either value only for ServerRedirect, preserving
the body without shareId and the canonical zero-version encoder. Ordinary PDUs
still require `0x10`; all other version values remain rejected.

Reference: FreeRDP/FreeRDP `5993fc75de802cd12186db9bf3e04934c9fb1dfe`,
`libfreerdp/core/peer.c` and `libfreerdp/core/rdp.c`. This prevents GNOME remote-login
handover from failing with invalid pdu_version at offset 6. No helper IPC,
credentials, certificate policy or persisted formats change.

Windows validation: the FreeRDP-format regression reproduced that exact error
before the fix and passed afterward. `cargo test -p ironrdp-testsuite-core --test
integration_tests_core --locked` passed 3047 tests (5 ignored), including invalid
version and truncated-body regressions. `cargo clippy -p ironrdp-pdu --all-targets
--locked` passed with an existing warning. Both changed Rust files pass rustfmt
checks. Live GNOME handover was verified with the version-set fix below.

## GNOME RDSTLS encrypted redirection authentication

GNOME remote login can send `LB_PASSWORD_IS_PK_ENCRYPTED` during handover.
The client now requires RDSTLS for that hop and carries the encrypted blob
unchanged in the password authentication request. TLS completes before the
capabilities/request/result exchange; MCS starts only after authentication
succeeds. The target certificate must exactly match the broker-provided DER
certificate, and an embedder's rejection remains authoritative. Client Info
contains neither the original password nor the encrypted redirection cookie.
Other redirection hops retain the original NLA/TLS policy and relay rules.

Reference: MS-RDPBCGR 2.2.13.1, 2.2.17.1, 2.2.17.2, 2.2.17.4 and 5.4.5.3.1.
Credential lengths are checked before encoding and retained request buffers
are zeroized. No persisted configuration or helper IPC contract changes.

This path requires the rustls backend used by NyaTerm. Native TLS rejects
certificate callbacks; RDCleanPath cannot enforce the target certificate and
is rejected for RDSTLS. Smart-card, Remote Credential Guard and Entra modes
are not combined with redirected RDSTLS password credentials. RDSTLS
cookie-based automatic reconnection is not implemented by this patch.

Windows validation: the GNOME encrypted-redirection regression failed with
"encrypted for RDSTLS, which is not supported" before the change. The core
suite passed 3055 tests (5 ignored), and the client suite passed 333 tests.
Final focused runs passed 8 connector tests and 6 client/redirection tests,
including fragmented TLS messages and the decoded MCS Connect Initial.
Client/connector Clippy with NyaTerm's rustls/clipboard/rdpdr/smartcard/sound
features passed with existing MSRV, unused-import/self and large-future
warnings. Changed-file formatting and diff checks passed.
CA-trusted mismatched-certificate handshake coverage remains unavailable.
That case is checked explicitly after TLS and marked
UNTESTED at that guard; loopback tests cover same-key/different-certificate
rejection and embedder rejection. Inbound RDSTLS messages are bounded and
property-tested; the connector is outside the protocol fuzzing harness.

## FreeRDP RDSTLS version sets

FreeRDP 3.32.1 advertises RDSTLS versions 1 and 2 with a supported-version
mask of `0x0003`. Accept that mask when version 1 is present, ignoring other
version bits, while retaining the strict eight-byte message and version 1
header. Password authentication still uses version 1, with unchanged target
certificate binding and authentication-result validation.

Reference: FreeRDP/FreeRDP `bf217a504e54cc719880c228e82353382cd7d4fa`,
`libfreerdp/core/rdstls.c`. This fixes rejection during GNOME 50.2 handover.
No persisted formats or helper IPC contracts change.

Windows validation: the `0x0003` regression failed before the change. The
core suite passed 3056 tests (5 ignored); the final focused RDSTLS suite
passed 10 tests, including unsupported masks, unknown bits, truncated and
oversized messages, failed authentication and credential redaction.

Live validation on November 27, 2026: the Windows NyaTerm helper connected
to Ubuntu with GNOME Remote Desktop 50.2 and FreeRDP 3.32.1. RDSTLS handover
completed and desktop frames arrived; the user confirmed the connection.


## Byte-budgeted decoded desktop output

`output_channel_with_pixel_budget` optionally caps decoded desktop output by
bytes instead of relying only on event count. Desktop packing reserves an output
slot and pixel lease before allocating, splits large updates into whole-row
regions of at most 4 MiB, and retains the reservation after dequeueing. Consumers
use `DesktopUpdate::into_parts_with_lease` to carry accounting through conversion,
queueing and actual output writes. Shared leases do not clone pixel allocations;
`DesktopUpdate` remains non-Clone. Aggregate snapshots expose current/peak
reserved bytes and blocked waits without recording session contents.

NyaTerm's helper uses a 64 MiB output budget, one conversion scratch allocation
of at most 4 MiB, and a 256 KiB stdout buffer. This is not a process-RSS bound:
the decoder's retained framebuffer, graphics caches and OS buffers are separate.
The old output-channel and desktop-parts APIs remain available; legacy
`into_parts` deliberately detaches accounting. Latest-only full-image delivery,
RDP wire data, helper IPC and persisted formats are unchanged.

Linux validation: `cargo test -p ironrdp-testsuite-extra --locked --test
integration_tests_extra client::output_channel` passed 13 tests, covering
retained/downstream lease ownership, clone ownership, peak/wait accounting,
cancellation, closed consumers and existing drop policies. The NyaTerm helper
using this local fork passed 108 unit and 12 lifecycle tests, including lease
retention through buffered stdout flush and write failure. Live Windows/macOS
sessions and GPU/display performance were not measured in this environment.


## Responsive active loop under display backpressure

For byte-budgeted desktop submissions with separate cursor presentation, the
active session retains only pending region geometry and publishes each stripe
when its output slot and pixel lease are available. Server TCP/UDP processing
and deferred video composition pause while those regions reference the retained
framebuffer; keyboard/mouse input, resize requests, timers and close signals
continue. Requested full refreshes coalesce behind the current submission.
Graceful shutdown abandons unfinished display geometry so the server's shutdown
acknowledgement can still be read. Software-cursor and unbudgeted callers retain
the existing synchronous submission path.

Linux validation: `cargo test -p ironrdp-client --lib --features
rustls,clipboard,udp,rdpdr --locked` passed 67 tests. A synthetic active session
holds the entire pixel budget while sending a key release, then independently
checks immediate close and graceful close with server EOF. Existing submission,
reactivation and resize tests pass, as does the 8192-by-8192 whole-row stripe
geometry check. The downstream helper passed 108 unit and 12 lifecycle tests.
Live multi-transport server behavior and Windows/macOS presentation remain
unmeasured here; no wire, helper IPC, settings or credential contracts change.

`cargo clippy -p ironrdp-client --all-targets --features
rustls,clipboard,udp,rdpdr --locked` passed with existing MSRV, unused-self and
unrelated large-future warnings. Changed-file formatting and diff checks passed.

## Windows child file opens (2026-12-20)

The download-only drive still called the removed open_file function.
FileHandle::open_child now passes the same final_file_object_attributes
as other relative file opens, preserving the reparse-point policy.
Validated on Linux with cargo +stable check -p ironrdp-rdpdr-native --target x86_64-pc-windows-gnu --tests.

## Linux download publication on musl (2026-12-20)

nix 0.31 omits renameat2 on musl. Use rustix renameat_with and NOREPLACE
on Linux to preserve atomic collision handling without a check-then-rename
fallback. All 175 nix_backend tests passed on x86_64-unknown-linux-musl,
including download_sink_publication_never_replaces_a_racing_destination.

## 2026-12-26 upstream synchronization

Branch nyaterm follows upstream 148a65df2f089d6ee436b2519f02b5dbb81ea157.
Previous head c84db4a6faddfc908fa0ba10319857229ae39f9b is retained at backup/nyaterm-sync-20261226-c84db4a6fadd.

Preserve early session notifications, connector, client and RDPDR behavior and use the synchronized SSPI fork at 7f3ebc9f.

Validation on Linux x86_64 with Rust 1.94.1. 128 connector and 72 native RDPDR tests passed. Clippy passed for the client with rdpdr, rustls and clipboard, connector and native RDPDR libraries.
