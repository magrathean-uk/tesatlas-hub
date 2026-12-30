// SPDX-License-Identifier: AGPL-3.0-only

//! The project name that tests plant and look for, put together at run time so that
//! no source text holds it.

pub(crate) fn forbidden_name() -> &'static str {
    static NAME: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| ["tesl", "amate"].concat());
    NAME.as_str()
}
