// SPDX-License-Identifier: AGPL-3.0-only

/// Sets the core file size limit to zero, soft and hard, so that a crash leaves
/// no memory image on the disk. A failure is ignored: recording goes on. The
/// process stays dumpable, because the operator channel reads
/// `/proc/<peer pid>/exe`.
#[cfg(unix)]
fn disable_core_dumps() {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let _ = setrlimit(Resource::Core, Rlimit { current: Some(0), maximum: Some(0) });
}

#[cfg(all(test, unix))]
mod core_limit_tests {
    use super::disable_core_dumps;
    use rustix::process::{Resource, getrlimit};

    /// Says nothing where the hard limit is zero before the call.
    #[test]
    fn the_core_limit_is_zero_and_cannot_be_raised() {
        disable_core_dumps();
        let limit = getrlimit(Resource::Core);
        assert_eq!((limit.current, limit.maximum), (Some(0), Some(0)));
    }
}
