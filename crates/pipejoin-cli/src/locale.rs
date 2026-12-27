//! Pure locale gate for the C/POSIX parity envelope.

use std::ffi::{OsStr, OsString};

const CATEGORIES: [&str; 3] = ["LC_CTYPE", "LC_COLLATE", "LC_NUMERIC"];

fn is_qualifying(value: &OsStr) -> bool {
    value == OsStr::new("C") || value == OsStr::new("POSIX")
}

fn effective_value<F>(lookup: &F, category: &str) -> OsString
where
    F: Fn(&str) -> Option<OsString>,
{
    let keys: [&str; 3] = ["LC_ALL", category, "LANG"];
    for key in keys {
        if let Some(value) = lookup(key)
            && !value.is_empty()
        {
            return value;
        }
    }
    OsString::from("C")
}

/// Whether the effective CTYPE, COLLATE, and NUMERIC locales are all C/POSIX.
pub(crate) fn locale_gate<F>(lookup: F) -> bool
where
    F: Fn(&str) -> Option<OsString>,
{
    CATEGORIES
        .iter()
        .all(|category| is_qualifying(&effective_value(&lookup, category)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn gate(pairs: &[(&str, &str)]) -> bool {
        let map: BTreeMap<String, OsString> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), OsString::from(*value)))
            .collect();
        locale_gate(|key| map.get(key).cloned())
    }

    #[test]
    fn unset_and_c_values_pass() {
        assert!(gate(&[]));
        assert!(gate(&[("LANG", "C")]));
        assert!(gate(&[("LANG", "POSIX")]));
        assert!(gate(&[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")]));
        assert!(gate(&[("LC_ALL", "POSIX"), ("LANG", "en_US.UTF-8")]));
    }

    #[test]
    fn non_c_locales_fail() {
        assert!(!gate(&[("LC_ALL", "C.UTF-8")]));
        assert!(!gate(&[("LANG", "en_US.UTF-8")]));
        assert!(!gate(&[("LANG", "C"), ("LC_COLLATE", "en_US.UTF-8")]));
        assert!(!gate(&[("LANG", "C"), ("LC_NUMERIC", "de_DE.UTF-8")]));
        assert!(!gate(&[("LANG", "C"), ("LC_CTYPE", "en_US.UTF-8")]));
    }

    #[test]
    fn empty_values_fall_through_precedence() {
        assert!(gate(&[
            ("LC_ALL", ""),
            ("LC_CTYPE", "C"),
            ("LC_COLLATE", "C"),
            ("LC_NUMERIC", "C"),
            ("LANG", "en_US.UTF-8"),
        ]));
        assert!(!gate(&[
            ("LC_ALL", ""),
            ("LC_CTYPE", "C"),
            ("LC_COLLATE", "C"),
            ("LC_NUMERIC", ""),
            ("LANG", "en_US.UTF-8"),
        ]));
        assert!(!gate(&[
            ("LC_ALL", ""),
            ("LC_CTYPE", "C"),
            ("LC_COLLATE", ""),
            ("LC_NUMERIC", "C"),
            ("LANG", "en_US.UTF-8"),
        ]));
        assert!(gate(&[("LC_ALL", ""), ("LANG", "")]));
    }

    #[test]
    fn lc_all_overrides_category_variables() {
        assert!(gate(&[
            ("LC_ALL", "C"),
            ("LC_COLLATE", "en_US.UTF-8"),
            ("LC_NUMERIC", "de_DE.UTF-8"),
        ]));
        assert!(!gate(&[("LC_ALL", "C.UTF-8"), ("LC_COLLATE", "C")]));
    }
}
