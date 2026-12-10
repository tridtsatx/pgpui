//! Run-time loading of the C libraries behind this crate's FFI.
//!
//! Upstream links libxkbcommon at build time, which puts it into the binary's `NEEDED` list: the
//! binary then refuses to start on a machine without the library, even when the code that uses it
//! never runs. Here every foreign function is a field of a table filled in by `dlopen`, behind a
//! wrapper with the upstream name and signature, so the rest of the crate is unchanged.
//!
//! The first call of any wrapper loads the library and panics if that fails; call
//! [`xkb::ffi::load`](crate::xkb::ffi::load) (and `xkb::x11::ffi::load` for the X11 helpers) at
//! start-up to get the failure as a value instead.

use std::fmt;
use std::sync::OnceLock;

use libloading::Library;

/// A library, or one of its functions, could not be loaded.
#[derive(Debug, Clone)]
pub struct LoadError {
    library: &'static str,
    reason: String,
}

impl LoadError {
    /// The file name that was looked up, e.g. `libxkbcommon.so.0`.
    pub fn library(&self) -> &'static str {
        self.library
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "cannot load {}: {}", self.library, self.reason)
    }
}

impl std::error::Error for LoadError {}

/// A loaded library, kept for the life of the process so function pointers into it stay valid.
pub(crate) struct Loaded {
    soname: &'static str,
    library: Library,
}

/// Opens `soname` on the first call; later calls return that first outcome.
pub(crate) fn open(
    cell: &'static OnceLock<Result<Loaded, LoadError>>,
    soname: &'static str,
) -> Result<&'static Loaded, LoadError> {
    cell.get_or_init(|| {
        // SAFETY: libxkbcommon and libxkbcommon-x11 have no initialisers with preconditions.
        unsafe { Library::new(soname) }
            .map(|library| Loaded { soname, library })
            .map_err(|error| LoadError {
                library: soname,
                reason: error.to_string(),
            })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Looks up `name` (NUL-terminated) as a `T`, which the caller declares to match the C signature.
pub(crate) unsafe fn symbol<T: Copy>(loaded: &'static Loaded, name: &str) -> Result<T, LoadError> {
    unsafe { loaded.library.get::<T>(name.as_bytes()) }
        .map(|symbol| *symbol)
        .map_err(|error| LoadError {
            library: loaded.soname,
            reason: error.to_string(),
        })
}

/// Declares foreign functions loaded from `$library` (a `fn() -> Result<&'static Loaded,
/// LoadError>`): a function table, `load_functions` to fill it, and one `pub unsafe fn` wrapper
/// per entry.
macro_rules! dynamic_functions {
    (
        $library:path;
        $( fn $name:ident($($argument:ident: $type:ty),* $(,)?) $(-> $return_type:ty)?; )*
    ) => {
        struct Functions {
            $( $name: unsafe extern "C" fn($($type),*) $(-> $return_type)?, )*
        }

        static FUNCTIONS: ::std::sync::OnceLock<
            Result<Functions, $crate::dynamic::LoadError>,
        > = ::std::sync::OnceLock::new();

        fn functions() -> Result<&'static Functions, $crate::dynamic::LoadError> {
            FUNCTIONS
                .get_or_init(|| {
                    let loaded = $library()?;
                    Ok(Functions {
                        $( $name: unsafe {
                            $crate::dynamic::symbol(
                                loaded,
                                concat!(stringify!($name), "\0"),
                            )?
                        }, )*
                    })
                })
                .as_ref()
                .map_err(Clone::clone)
        }

        /// Loads the library and resolves every function declared here.
        pub(crate) fn load_functions() -> Result<(), $crate::dynamic::LoadError> {
            functions().map(|_| ())
        }

        $(
            pub unsafe fn $name($($argument: $type),*) $(-> $return_type)? {
                match functions() {
                    Ok(functions) => unsafe { (functions.$name)($($argument),*) },
                    Err(error) => panic!("{error}"),
                }
            }
        )*
    };
}

pub(crate) use dynamic_functions;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_library_is_an_error_naming_it() {
        static CELL: OnceLock<Result<Loaded, LoadError>> = OnceLock::new();
        let error = open(&CELL, "libxkbcommon-does-not-exist.so.99")
            .err()
            .expect("a library that does not exist cannot load");
        assert_eq!(error.library(), "libxkbcommon-does-not-exist.so.99");
        assert!(error.to_string().contains("libxkbcommon-does-not-exist"));
        // The outcome is cached, error included.
        assert!(open(&CELL, "libxkbcommon-does-not-exist.so.99").is_err());
    }
}
