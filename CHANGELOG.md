# Changelog

## Unreleased (0.8.0)

### Breaking

- New feature `bundled` (enabled by default in `arzmq` and `arzmq-sys`) builds `libzmq`, `openpgm` and `NORM` from
  source. It is a shorthand for `bundled-zmq`, `bundled-pgm`, `bundled-norm` and `bundled-vmci`, which select each
  library separately. Without `bundled-zmq`, `libzmq >= 4.3.0` is taken from the system through `pkg-config`
  (`vcpkg` on MSVC). Without `bundled-pgm` or `bundled-norm`, `openpgm-5.3` (or `openpgm-5.2`) or `norm` are taken
  from the system through `pkg-config` (not on MSVC); `protokit` is only built together with the bundled `NORM`. Users
  that depend on `arzmq` with `default-features = false` now get the system libraries unless they enable `bundled`.
- New feature `bundled-curve` enables `curve` and builds `libsodium` from source through `libsodium-sys-stable`. It is
  not part of `bundled`, so no `libsodium` is compiled unless you ask for it; without it, `libsodium` is looked up
  through `pkg-config` (`vcpkg` on MSVC). `gssapi` stays system-only.
- New feature `bundled-vmci` (part of `bundled`) selects the vendored VMware `vmci_sockets.h` for `vmci`. Without it,
  Linux uses the kernel header `linux/vm_sockets.h` with a small shim; other platforms keep the vendored header. The
  shim has only been compile-tested.
- New feature `vsock` builds the `vsock://` transport of `libzmq` on Linux (kernel headers of Linux 5.6 or newer; ignored
  with a build warning elsewhere). `Capability::Vsock` reports it. `Capability` is `#[non_exhaustive]` now, so that
  further capabilities do not break downstream matches again; exhaustive matches on it need a wildcard arm.
- `libsodium` is no longer looked up through `system-deps` but through `pkg-config` (`vcpkg` on MSVC) directly, so the
  `SYSTEM_DEPS_LIBSODIUM_*` environment variables have no effect anymore; use the `pkg-config` ones instead.
- `openpgm-sys` and `libnorm-sys` got the feature `bundled` (default) as well. `libnorm-sys` only depends on
  `protokit-sys` with it.
- Without `bundled-zmq`, `draft-api` requires a system `libzmq` built with drafts; the build fails otherwise. The features
  `curve`, `gssapi`, `pgm`, `norm`, `vmci` and `native` only configure the bundled build and trigger a build warning.

### Fixed

- The build scripts of `arzmq-sys`, `openpgm-sys`, `libnorm-sys` and `protokit-sys` now decide on the target platform
  (`CARGO_CFG_TARGET_*`) instead of the host they run on, which matters when cross-compiling. As a consequence `vcpkg` is
  an ordinary build dependency of `arzmq-sys` now.
- `vsock` and `vmci` can be enabled together with the kernel header shim.

### Internal

- The tests of `has_capability` check what the build script and the enabled features guarantee, not only that both agree.
  A CI step checks that `draft-api` is rejected for a system `libzmq` without drafts.
- The CI compiles through `sccache` (GitHub Actions cache), runs macOS jobs on the Intel runner `macos-26-intel` instead of
  `macos-latest` (arm64 runners are rarely available) and cross-checks `aarch64-apple-darwin` there.

## 0.7.1

Patch release without changes to the public API.

### Fixed

- The minimum version of `parking_lot` is `0.12.5` now. With `-Z minimal-versions` the former bound `>=0.12` resolved to
  `parking_lot 0.12.0` and `lock_api 0.4.6`, with which the test binary crashed with an access violation on Windows.

### Internal

- The unit tests of `curve_keygen` and `curve_public` only expect working keys if libzmq was built with curve and check
  the error message otherwise.
- The CI runs on `ubuntu-26.04` instead of `ubuntu-latest`.

## 0.7.0

Contains breaking changes for downstream code, hence the minor bump of the `0.y.z` version.

### Breaking

- `Sender`, `Receiver`, `MonitorReceiver` are sealed (supertrait `sealed::Sealed`). They can still be used as bounds and
  called, but no longer be implemented outside of `arzmq`. This allows adding methods without further breaking changes.
- `ZmqError` is `#[non_exhaustive]` and now implements `Copy`, `Hash` and `From<ZmqError> for io::Error`.
- `get_sockopt_bytes` returns the option value without the trailing NUL byte. Use `get_sockopt_string` for string
  options. `routing_id()` getters read binary-safe.
- `Socket::poll` returns the occurred `PollEvents` instead of silently mapping the event count.
- The sys crates no longer compile with `-march=native` by default. Enable the new feature `native` to get it back.
- `protokit-sys`, `libnorm-sys` and `openpgm-sys` no longer have the `bindings` feature. The C++ headers of the first two
  cannot be processed by `bindgen`, and nothing used the generated bindings.
- `tokio`, `smol` and `smol-macros` are dev-dependencies. The features `examples-tokio` and `examples-smol` imply
  `futures`.

### Added

- Endpoint handles `BoundEndpoint` and `ConnectedEndpoint`, additive to `bind`/`connect`.
- `recv_msg_wait`/`send_msg_wait`/`send_multipart_wait` (`futures`, unix): wait until the operation can complete,
  safe with several concurrent waiters. `recv_msg_async` keeps returning immediately with `Again`.
- `MultipartStream`/`OwnedMultipartStream` (`Stream<Item = ZmqResult<MultipartMessage>>`), `MultipartSink` (`Sink`),
  `MonitorEventStream` (`futures`, unix).
- `Poller` to wait for events on several sockets at once.
- `routing_id_bytes`/`set_routing_id_bytes` (and `set_connect_routing_id_bytes`) for binary routing ids.
- `Message::as_bytes`, indexing and iteration of `MultipartMessage`.

### Fixed

- `libnorm-sys` no longer scans the self-referencing `vendor/norp` directory when packaging.
- Lost wake-ups with several tasks waiting on the same socket.
- Panics (`unreachable!`) on unexpected errno values in the ffi layer now surface as `ZmqError`.
- `proxy()` returns the error of `zmq_proxy` instead of panicking.
