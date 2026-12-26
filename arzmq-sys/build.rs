extern crate core;

use core::error::Error;
use std::{
    env, fs,
    fs::File,
    io::Write,
    path::{Path, PathBuf},
};

use cc::Build;
#[cfg(feature = "bundled-curve")]
use filetime as _;
#[cfg(feature = "bundled-curve")]
use rle_decode_fast as _;
use system_deps::{Config, Dependencies};
use tap::{TapFallible, TapOptional};

static DEFAULT_SOURCES: &[&str] = &[
    "address",
    "channel",
    "client",
    "clock",
    "ctx",
    "curve_client",
    "curve_mechanism_base",
    "curve_server",
    "dealer",
    "decoder_allocators",
    "devpoll",
    "dgram",
    "dish",
    "dist",
    "endpoint",
    "epoll",
    "err",
    "fq",
    "gather",
    "gssapi_client",
    "gssapi_mechanism_base",
    "gssapi_server",
    "io_object",
    "io_thread",
    "ip_resolver",
    "ip",
    "ipc_address",
    "ipc_connecter",
    "ipc_listener",
    "kqueue",
    "lb",
    "mailbox_safe",
    "mailbox",
    "mechanism_base",
    "mechanism",
    "metadata",
    "msg",
    "mtrie",
    "norm_engine",
    "null_mechanism",
    "object",
    "options",
    "own",
    "pair",
    "peer",
    "pgm_receiver",
    "pgm_sender",
    "pgm_socket",
    "pipe",
    "plain_client",
    "plain_server",
    "poll",
    "poller_base",
    "polling_util",
    "pollset",
    "precompiled",
    "proxy",
    "pub",
    "pull",
    "push",
    "radio",
    "radix_tree",
    "random",
    "raw_decoder",
    "raw_encoder",
    "raw_engine",
    "reaper",
    "rep",
    "req",
    "router",
    "scatter",
    "select",
    "server",
    "session_base",
    "signaler",
    "socket_base",
    "socket_poller",
    "socks_connecter",
    "socks",
    "stream_connecter_base",
    "stream_engine_base",
    "stream_listener_base",
    "stream",
    "sub",
    "tcp_address",
    "tcp_connecter",
    "tcp_listener",
    "tcp",
    "thread",
    "timers",
    "tipc_address",
    "tipc_connecter",
    "tipc_listener",
    "trie",
    "udp_address",
    "udp_engine",
    "v1_decoder",
    "v1_encoder",
    "v2_decoder",
    "v2_encoder",
    "v3_1_encoder",
    "vmci_address",
    "vmci_connecter",
    "vmci_listener",
    "vmci",
    "ws_address",
    "ws_connecter",
    "ws_decoder",
    "ws_encoder",
    "ws_engine",
    "ws_listener",
    "xpub",
    "xsub",
    "zap_client",
    "zmq_utils",
    "zmq",
    "zmtp_engine",
];

fn add_cpp_sources(build: &mut Build, root: impl AsRef<Path>, files: &[&str]) {
    build.cpp(true);
    let root = root.as_ref();
    build.files(files.iter().map(|src| {
        let mut p = root.join(src);
        p.set_extension("cpp");
        println!("cargo:rerun-if-changed={}", p.display());
        p
    }));
    build.include(root);
}

fn add_c_sources(build: &mut Build, root: impl AsRef<Path>, files: &[&str]) {
    let root = root.as_ref();
    // Temporarily use c instead of c++.
    build.cpp(false);
    build.files(files.iter().map(|src| {
        let mut p = root.join(src);
        p.set_extension("h");
        println!("cargo:rerun-if-changed={}", p.display());
        p.set_extension("c");
        println!("cargo:rerun-if-changed={}", p.display());
        p
    }));

    build.include(root);
}

fn target_has(key: &str, value: &str) -> bool {
    env::var(format!("CARGO_CFG_TARGET_{}", key.to_uppercase()))
        .is_ok_and(|values| values.split(',').any(|item| item == value))
}

fn emit_static_libs_in<D>(dir: D)
where
    D: AsRef<Path>,
{
    let dir = dir.as_ref();
    let msvc = target_has("env", "msvc");
    let lib_extension = if msvc { "lib" } else { "a" };

    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|entry| {
            entry.ok().filter(|dir_entry| {
                let path = dir_entry.path();
                path.is_file() && path.extension().is_some_and(|ext| ext == lib_extension)
            })
        })
        .for_each(|entry| {
            if let Some(lib_name) = entry.path().file_stem() {
                if let Some(parent) = entry.path().parent() {
                    println!("cargo:rustc-link-search=native={}", parent.display());
                }
                if msvc {
                    println!("cargo::rustc-link-lib={}", lib_name.display());
                } else {
                    let lib = lib_name.to_string_lossy();
                    println!(
                        "cargo::rustc-link-lib=static={}",
                        lib.strip_prefix("lib").unwrap_or(&lib)
                    );
                }
            }
        });
}

fn check_low_level_compilation<S, F>(c_src: S, configure_build: F) -> Result<bool, Box<dyn Error>>
where
    S: AsRef<str>,
    F: FnOnce(&mut Build) -> &mut Build,
{
    let out_dir = env::var("OUT_DIR")?;
    let out_dir = PathBuf::from(&out_dir);
    let check_compile = tempfile::Builder::new()
        .prefix("check_compile")
        .tempdir_in(out_dir)?;

    let src_path = check_compile.path().join("check_compile.c");
    {
        let mut src_file = File::create(&src_path)?;
        src_file.write_all(c_src.as_ref().as_bytes())?;
        src_file.flush()?;
    }

    let mut builder = Build::new();
    let mut compile_command = configure_build(&mut builder).get_compiler().to_command();

    compile_command.arg(src_path);

    let output = check_compile.path().join("check_compile");
    if target_has("env", "msvc") {
        compile_command
            .arg("/c")
            .arg(format!("/Fo{}", output.display()));
    } else {
        compile_command.arg("-o").arg(output);
    }

    Ok(compile_command.status().map(|status| status.success())?)
}

fn check_strlcpy() -> Result<bool, Box<dyn Error>> {
    check_low_level_compilation(
        r#"
#include <string.h>

int main() {
    char buf[1];
    (void)strlcpy(buf, "a", 1);
    return 0;
}
"#,
        |build| build.warnings(false),
    )
}

fn check_ipc_headers() -> Result<bool, Box<dyn Error>> {
    check_low_level_compilation(
        r#"
#include <winsock2.h>
#include <afunix.h>

int main() {
    SOCKET sock = INVALID_SOCKET;
    int family = AF_UNIX;
    return 0;
}
"#,
        |build| build.warnings(false),
    )
}

fn check_cxx11() -> Result<bool, Box<dyn Error>> {
    check_low_level_compilation(
        r#"
int main(void) {
    return 0;
}
"#,
        |build| {
            build
                .cpp(true)
                .warnings(true)
                .warnings_into_errors(true)
                .std("c++11")
        },
    )
}

fn create_platform_hpp_shim(build: &mut Build) -> Result<(), Box<dyn Error>> {
    let out_includes = PathBuf::from(env::var("OUT_DIR")?);

    let mut f = File::create(out_includes.join("platform.hpp"))?;
    f.write_all(
        b"#ifndef __ZMQ_PLATFORM_HPP_INCLUDED__
#define __ZMQ_PLATFORM_HPP_INCLUDED__
#endif
        ",
    )?;
    f.sync_all()?;

    build.include(out_includes);

    Ok(())
}

fn configure(build: &mut Build) -> Result<(), Box<dyn Error>> {
    let libraries = Config::new().probe()?;

    let vendor = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor");

    if !target_has("env", "msvc") {
        build.flags([
            "-Wno-unused-function",
            "-Wno-deprecated",
            "-Wno-unused-parameter",
            "-Wno-ignored-qualifiers",
            "-Wno-implicit-fallthrough",
            "-Wno-missing-field-initializers",
            "-Wno-missing-braces",
        ]);
    }

    build
        .define("ZMQ_BUILD_TESTS", "OFF")
        .include(vendor.join("include"));

    add_cpp_sources(build, vendor.join("src"), DEFAULT_SOURCES);

    walkdir::WalkDir::new(vendor.join("src"))
        .into_iter()
        .filter(|entry| {
            entry.as_ref().is_ok_and(|dir_entry| {
                dir_entry.path().is_file()
                    && dir_entry
                        .path()
                        .extension()
                        .is_some_and(|dir_path| dir_path.to_string_lossy() == "hpp")
            })
        })
        .for_each(|entry| {
            if let Ok(dir_entry) = entry {
                println!("cargo:rerun-if-changed={}", dir_entry.path().display());
            }
        });

    libraries
        .iter()
        .iter()
        .filter(|(name, _lib)| *name == "gnutls")
        .for_each(|(_name, lib)| {
            add_cpp_sources(build, vendor.join("src"), &["wss_address", "wss_engine"]);
            build.includes(&lib.include_paths);
        });

    add_c_sources(build, vendor.join("external/sha1"), &["sha1.c"]);

    build
        .define("ZMQ_USE_CV_IMPL_STL11", None)
        .define("ZMQ_STATIC", None)
        .define("ZMQ_USE_BUILTIN_SHA1", None)
        .define("ZMQ_HAVE_WS", None);

    create_platform_hpp_shim(build)?;

    if target_has("os", "windows") {
        if !target_has("env", "gnu") {
            add_c_sources(build, vendor.join("external/wepoll"), &["wepoll.c"]);
        }

        build
            .define("ZMQ_HAVE_WINDOWS", None)
            .define("ZMQ_IOTHREAD_POLLER_USE_EPOLL", None)
            .define("ZMQ_POLL_BASED_ON_POLL", None)
            .define("_WIN32_WINNT", "0x0600")
            .define("ZMQ_HAVE_STRUCT_SOCKADDR_UN", None);

        println!("cargo::rustc-link-lib=Advapi32");
        println!("cargo::rustc-link-lib=wsock32");
        println!("cargo::rustc-link-lib=ws2_32");
        println!("cargo::rustc-link-lib=Iphlpapi");

        if target_has("env", "msvc") {
            build.flag_if_supported("/GL-").flag_if_supported("/EHsc");
        } else {
            build.define("HAVE_STRNLEN", None);
        }

        if !target_has("vendor", "uwp") && check_ipc_headers().unwrap_or(false) {
            build.define("ZMQ_HAVE_IPC", None);
        }
    }

    if target_has("os", "linux") {
        build
            .define("ZMQ_HAVE_LINUX", None)
            .define("ZMQ_IOTHREAD_POLLER_USE_EPOLL", None)
            .define("ZMQ_POLL_BASED_ON_POLL", None)
            .define("ZMQ_HAVE_IPC", None);

        build
            .define("HAVE_STRNLEN", None)
            .define("ZMQ_HAVE_UIO", None)
            .define("ZMQ_HAVE_STRUCT_SOCKADDR_UN", None);

        if target_has("os", "android") || target_has("env", "musl") {
            build.define("ZMQ_HAVE_STRLCPY", None);
        }
    }

    if target_has("os", "macos") || target_has("os", "freebsd") {
        build
            .define("ZMQ_IOTHREAD_POLLER_USE_KQUEUE", None)
            .define("ZMQ_POLL_BASED_ON_POLL", None)
            .define("HAVE_STRNLEN", None)
            .define("ZMQ_HAVE_UIO", None)
            .define("ZMQ_HAVE_IPC", None)
            .define("ZMQ_HAVE_STRUCT_SOCKADDR_UN", None)
            .define("ZMQ_HAVE_STRLCPY", None);
    }

    if target_has("env", "gnu") && check_strlcpy().unwrap_or(false) {
        build.define("ZMQ_HAVE_STRLCPY", None);
    }

    if !target_has("env", "msvc") && check_cxx11().unwrap_or(false) {
        build.std("c++11");
    }

    #[cfg(feature = "draft-api")]
    build.define("ZMQ_BUILD_DRAFT_API", None);

    check_curve_config(build)?;
    check_gssapi_config(build, &libraries)?;
    check_pgm_config(build)?;
    check_norm_config(build)?;
    check_vsock_config(build)?;
    check_vmci_config(build)
}

fn check_curve_config(build: &mut Build) -> Result<(), Box<dyn Error>> {
    if cfg!(not(feature = "curve")) {
        return Ok(());
    }

    let include_paths = if cfg!(feature = "bundled-curve") {
        Some(vec![bundled_libsodium_include()?])
    } else {
        probe_system_libsodium()
    };

    if let Some(include_paths) = include_paths {
        build
            .define("ZMQ_USE_LIBSODIUM", None)
            .define("ZMQ_HAVE_CURVE", None)
            .includes(include_paths);

        if cfg!(feature = "bundled-curve") {
            // libsodium-sys-stable links libsodium statically, but its headers declare dllimport symbols on MSVC without this
            build.define("SODIUM_STATIC", None);
        }
    }

    Ok(())
}

fn bundled_libsodium_include() -> Result<PathBuf, Box<dyn Error>> {
    let reported = PathBuf::from(env::var("DEP_SODIUM_INCLUDE")?);
    // libsodium-sys-stable reports `installed/include` for the precompiled MSVC archive, which ships `libsodium/include`
    let precompiled_msvc = reported.with_file_name("libsodium").join("include");

    [reported.clone(), precompiled_msvc]
        .into_iter()
        .find(|path| path.join("sodium.h").is_file())
        .ok_or_else(|| format!("sodium.h not found in {}", reported.display()).into())
}

fn probe_system_libsodium() -> Option<Vec<PathBuf>> {
    if target_has("env", "msvc") {
        return vcpkg::find_package("libsodium")
            .ok()
            .map(|library| library.include_paths);
    }

    pkg_config::Config::new()
        .atleast_version("1.0")
        .probe("libsodium")
        .ok()
        .map(|library| library.include_paths)
}

fn check_gssapi_config(build: &mut Build, libraries: &Dependencies) -> Result<(), Box<dyn Error>> {
    if cfg!(not(feature = "gssapi")) {
        return Ok(());
    }

    libraries.get_by_name("gssapi").tap_some(|lib| {
        build.define("HAVE_LIBGSSAPI_KRB5", None);
        build.includes(&lib.include_paths);
    });

    if target_has("env", "msvc") {
        let _ = vcpkg::Config::new().find_package("krb5").tap_ok(|lib| {
            build.define("HAVE_LIBGSSAPI_KRB5", None);
            build.includes(&lib.include_paths);
        });
    }

    Ok(())
}

fn check_pgm_config(build: &mut Build) -> Result<(), Box<dyn Error>> {
    if cfg!(not(feature = "pgm")) {
        return Ok(());
    }

    build.define("ZMQ_HAVE_OPENPGM", None);
    if target_has("os", "macos") {
        build.define("restrict", "__restrict__");
    }

    if let Ok(include_dir) = env::var("DEP_PGM_INCLUDE") {
        build.include(include_dir);
    }

    if cfg!(feature = "bundled-pgm") {
        emit_static_libs_in(env::var("DEP_PGM_LIB")?);
    }

    Ok(())
}

fn check_norm_config(build: &mut Build) -> Result<(), Box<dyn Error>> {
    if cfg!(not(feature = "norm")) {
        return Ok(());
    }

    build.define("ZMQ_HAVE_NORM", None);

    if let Ok(include_dir) = env::var("DEP_NORM_INCLUDE") {
        build.include(include_dir);
    }

    if cfg!(feature = "bundled-norm") {
        build.include(env::var("DEP_NORM_PROTOKIT_INCLUDE")?);
        emit_static_libs_in(env::var("DEP_NORM_PROTOKIT_LIB")?);
        emit_static_libs_in(env::var("DEP_NORM_LIB")?);
    }

    if target_has("os", "windows") {
        println!("cargo:rustc-link-lib=user32");
    }

    Ok(())
}

fn check_vsock_headers() -> Result<bool, Box<dyn Error>> {
    check_low_level_compilation(
        r#"
#include <sys/socket.h>
#include <linux/vm_sockets.h>

int main(void) {
    return AF_VSOCK == 0 || VMADDR_CID_LOCAL == 0;
}
"#,
        |build| build.warnings(false),
    )
}

fn check_vsock_config(build: &mut Build) -> Result<(), Box<dyn Error>> {
    if cfg!(not(feature = "vsock")) {
        return Ok(());
    }

    if !check_vsock_headers().unwrap_or(false) {
        println!(
            "cargo:warning=feature `vsock` needs linux/vm_sockets.h with VMADDR_CID_LOCAL \
             (Linux 5.6 or newer) and is ignored"
        );
        return Ok(());
    }

    let vendor = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor");

    add_cpp_sources(
        build,
        vendor.join("src"),
        &["vsock_address", "vsock_connecter", "vsock_listener"],
    );
    build.define("ZMQ_HAVE_VSOCK", None);

    Ok(())
}

fn check_vmci_config(build: &mut Build) -> Result<(), Box<dyn Error>> {
    if cfg!(not(feature = "vmci")) {
        return Ok(());
    }

    let use_kernel_header =
        !cfg!(feature = "bundled-vmci") && env::var("CARGO_CFG_TARGET_OS")? == "linux";
    let vmci = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(if use_kernel_header {
        "vmci-linux"
    } else {
        "vmci"
    });

    build.define("ZMQ_HAVE_VMCI", None);

    build.cpp(false);
    build.include(vmci);

    Ok(())
}

fn build_zmq() -> Result<(), Box<dyn Error>> {
    let vendor = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor");

    let mut build = Build::new();
    configure(&mut build)?;

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let lib_dir = out_dir.join("lib");

    build.out_dir(&lib_dir).cpp(true);

    build.compile("zmq");

    emit_static_libs_in(&lib_dir);

    let include_dir = out_dir.join("include");
    if !include_dir.is_dir() {
        fs::create_dir_all(&include_dir)?;
    }

    let vendor_include_dir = vendor.join("include");

    walkdir::WalkDir::new(vendor_include_dir)
        .into_iter()
        .try_for_each(|include_file| {
            include_file
                .map(|file| fs::copy(file.path(), include_dir.join(file.file_name())))
                .map(|_| ())
        })?;

    println!("cargo:include={}", include_dir.display());
    println!("cargo:lib={}", lib_dir.display());
    println!("cargo:out={}", out_dir.display());

    Ok(())
}

struct SystemLibrary {
    include_paths: Vec<PathBuf>,
    link_paths: Vec<PathBuf>,
}

fn probe_system_zmq() -> Result<SystemLibrary, Box<dyn Error>> {
    if target_has("env", "msvc") {
        let library = vcpkg::find_package("zeromq")?;

        return Ok(SystemLibrary {
            include_paths: library.include_paths,
            link_paths: library.link_paths,
        });
    }

    let library = pkg_config::Config::new()
        .atleast_version("4.3.0")
        .probe("libzmq")?;

    if cfg!(feature = "draft-api") && !library.defines.contains_key("ZMQ_BUILD_DRAFT_API") {
        return Err(
            "feature `draft-api` needs a system libzmq built with drafts, but \
                    pkg-config reports none: enable feature `bundled-zmq` or install a \
                    libzmq built with draft support"
                .into(),
        );
    }

    Ok(SystemLibrary {
        include_paths: library.include_paths,
        link_paths: library.link_paths,
    })
}

fn emit_system_metadata(library: &SystemLibrary) -> Result<(), Box<dyn Error>> {
    if let Some(include_dir) = library.include_paths.first() {
        println!("cargo:include={}", include_dir.display());
    }

    if let Some(link_dir) = library.link_paths.first() {
        println!("cargo:lib={}", link_dir.display());
    }

    println!("cargo:out={}", env::var("OUT_DIR")?);

    Ok(())
}

fn warn_features_ignored_without_bundled_zmq() {
    ["curve", "gssapi", "pgm", "norm", "vmci", "vsock", "native"]
        .into_iter()
        .filter(|feature| {
            env::var_os(format!("CARGO_FEATURE_{}", feature.to_uppercase())).is_some()
        })
        .for_each(|feature| {
            println!(
                "cargo:warning=feature `{feature}` only configures the bundled libzmq build \
                 and has no effect without feature `bundled-zmq`"
            );
        });
}

fn generate_bindings(builder: bindgen::Builder) -> Result<(), Box<dyn Error>> {
    let builder = builder
        .size_t_is_usize(true)
        .derive_default(true)
        .derive_eq(true)
        .derive_partialeq(true)
        .derive_debug(true)
        .use_core()
        .allowlist_function("^zmq_.*")
        .allowlist_type("^zmq_.*")
        .allowlist_var("^ZMQ_.*")
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()));

    #[cfg(feature = "draft-api")]
    let builder = builder.clang_args(vec!["-DZMQ_BUILD_DRAFT_API=1"]);

    let bindings = builder.generate()?;

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    bindings.write_to_file(out_dir.join("bindings.rs"))?;

    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-env-changed=CARGO_CFG_FEATURE");

    if cfg!(feature = "bundled-zmq") {
        build_zmq()?;

        let vendor_include = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("vendor/include");
        let header = vendor_include.join("zmq.h");
        return generate_bindings(bindgen::Builder::default().header(header.to_string_lossy()));
    }

    warn_features_ignored_without_bundled_zmq();
    let library = probe_system_zmq()?;
    emit_system_metadata(&library)?;
    generate_bindings(
        bindgen::Builder::default()
            .header_contents("system_zmq.h", "#include <zmq.h>")
            .clang_args(
                library
                    .include_paths
                    .iter()
                    .map(|dir| format!("-I{}", dir.display())),
            ),
    )
}
