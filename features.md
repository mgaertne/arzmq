# Crate features
This crate offers to compile the underlying [`libzmq`](https://github.com/zeromq/libzmq) with different configurations 
based on your needs by enabling or disabling cargo features. In addition to that, there are several 
[`Rust-related features`](#rust-related-features) that you can enable or diable.

[`Below`](#libzmq-related-features) there is a brief overview, with steps for `Windows`, `Linux`, and `MacOs` for the 
underlying dependencies for `libzmq`. Other platforms might work as well, but are untested at this point. Let me know 
if you made experiences on unmentioned platforms, so that I can provide hints for others in similar situations.

## Rust-related features
The main Rust-related features are [`builder`](#builder), and [`futures`](#futures). [`builder`](#builder) is enabled 
by default.

### `builder`
Enables a builder API for the variouos socket types as well as the 0MQ context. Enabled by default.

### `futures`
Enables async futures for the different send and receive traits to use with an async runner like `tokio`, `smol`,
and the `futures` executor crate.

Besides `recv_msg_async`/`send_msg_async`, which return immediately with `Again` when the operation would block,
the feature provides waiting variants (`recv_msg_wait`, `send_msg_wait`, `send_multipart_wait`), the stream and sink
types `MultipartStream`, `OwnedMultipartStream`, `MultipartSink` and `MonitorEventStream`. Waiting is based on the
`ZMQ_FD` of the socket and therefore only available on unix.

### `native`
Compiles the bundled C and C++ sources with `-march=native`. The binaries then only run on CPUs that are at least as
capable as the build machine. Disabled by default.

## `libzmq`-related features
`libzmq` offers multiple configurations to include. As it was hard for me to figure out the different compilation 
options for me to finally succeed incorporating the different features in `libzmq`, I decided to include the approaches 
I ended up with here, so that others may be able to reproduce them.

With the exceptions of [`draft-api`](#draft-api) and [`vmci`](#vmci) you will have to install additional libraries on 
your system for the feature to work. By default, the compilation will succeed if the pre-requisites are not in place, 
but you will not be able to use the functionality. For convenience, that build script generates cfg-checks that you can
use to check `libzmq` capabilities, i.e.:

```no_run,ignore
#[cfg(zmq_has = "curve")]
fn only_working_when_curve_is_enabled_and_working() { ... }
```

will only compile in the function when `curve` is enabled and working.

### `bundled`
Builds `libzmq`, `openpgm`, `NORM` and `libsodium` from source and uses the vendored `vmci` header. Enabled by
default, and a shorthand for the following five features, which let you pick the system variant for each of them
separately:

- `bundled-zmq`: Without it, `libzmq` (at least 4.3.0) is looked up on the system through `pkg-config` (`vcpkg` on
  MSVC) and linked as installed. The features that configure the build (`curve`, `gssapi`, `pgm`, `norm`, `vmci`,
  `native`) have no effect then, and [`draft-api`](#draft-api) needs a system `libzmq` built with drafts.
- `bundled-pgm`: Without it, `openpgm-5.3` or `openpgm-5.2` is looked up through `pkg-config` (not on MSVC). Only relevant with
  `bundled-zmq` and `pgm`.
- `bundled-norm`: Without it, `norm` is looked up through `pkg-config` (not on MSVC); `protokit` is not built then. Only
  relevant with `bundled-zmq` and `norm`.
- `bundled-curve`: Without it, `libsodium` is looked up through `pkg-config` (`vcpkg` on MSVC). Only relevant with
  `bundled-zmq` and `curve`, but the library is built whenever the feature is on, as cargo cannot make a dependency
  conditional on two features.
- `bundled-vmci`: Without it, Linux uses the kernel header `linux/vm_sockets.h` with a small shim for the VMware
  functions instead of the vendored VMware header. Other platforms always use the vendored header. Only relevant with
  `bundled-zmq` and `vmci`.

### `draft-api`
Enables all the functionality from the `draft-api`. This includes various socket types like `Client`, `Peer`, as well 
as several socket and context options. There are no external dependendencies necessary beyond that.

### CURVE
CURVE authoritzation is provided through libsodium that can be installed through a package on all systems.

Alternatively, the feature `bundled-curve` builds libsodium from source through the `libsodium-sys-stable` crate, which
needs a C toolchain and `make`. It is part of `bundled`, so it is built by default even when `curve` is off; MSVC builds
are untested.

#### Linux
On Linux, you will have to install the `libsodium-dev` package through your package manager, i.e.
```bash,ignore
sudo apt-get install libgsodium-dev
```
Library locations will be gathered through pkg-config and linked staticallyy to the underlying `libzmq` library.

#### MacOS
On MacOS, `libsodium` can be installed via package managers like homebrew:
```shell,ignore
brew install libsodium
```
Library locations will be gathered through pkg-config and linked to the underlying `libzmq` library.

#### Windows
On Windows, you need to install libsodium through vcpkg.
```shell,ignore
vcpkg install --triplet "x64-windows-md" libsodium
```
Library locations will be gathered through vcpkg and linked statically to the underlying `libzmq` library.

### GSS API
GSS API authoritzation is provided through Kerberos. Linux and Windows systems have an implementation that can be 
installed. MacOS ships with the Kerberos framework, that you will have to configure.

#### Linux
On Linux, you will have to install the `libgssapi-krb5` package through your package manager, i.e.
```bash,ignore
sudo apt-get install libgssapi-krb5
```
Library locations will be gathered through pkg-config and linked staticallyy to the underlying `libzmq` library.

#### MacOS
On MacOS, the built-in Kerberos.Framework can be used, but you have to tell the build process about it by setting the 
following environment variables:
```shell,ignore
export SYSTEM_DEPS_GSSAPI_LIB_FRAMEWORK=Kerberos
export SYSTEM_DEPS_GSSAPI_NO_PKG_CONFIG=1
```
Library locations will be gathered through the provided Framework and linked staticallyy to the underlying `libzmq` 
library.

#### Windows
On Windows, you need to install krb5 through vcpkg.
```shell,ignore
vcpkg install krb5
```
Library locations will be gathered through vcpkg and linked dynamically to the underlying `libzmq` library.

### PGM
PGM is provided through the [`openpgm`](https://github.com/steve-o/openpgm) project. The latest 
[`openpgm`](https://github.com/steve-o/openpgm) version will be built during the build process, if the feature `PGM` 
is enabled.

### NACK-Oriented Reliable Multicast (NORM)
NORM is provided through the [`NORM`](https://github.com/USNavalResearchLaboratory/norm) project. The latest
[`NORM`](https://github.com/USNavalResearchLaboratory/norm) version will be built during the build process, if the 
feature `norm` is enabled.

### `vmci`
Enables the VMware socket types for connecting to a virtual machine. There are no external dependendencies necessary 
beyond that as the functionality can be compiled in from a simple header file on all platforms. On Linux, the kernel
header `linux/vm_sockets.h` can be used instead of the vendored VMware header by disabling `bundled-vmci`. The shim
around it is only compile-tested.

### `vsock`
Enables the `vsock://` transport for communicating between a host and its virtual machines through the kernel's
`AF_VSOCK` address family, which works with KVM, VMware and others. It is Linux only and needs the kernel headers of
Linux 5.6 or newer (`VMADDR_CID_LOCAL`); on other systems the feature is ignored with a build warning. There are no
external dependencies beyond that. Check `has_capability(Capability::Vsock)` to see whether it ended up in the build.
