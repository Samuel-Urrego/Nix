use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

/// Reads the first `x.y.z` in a command's output, ignoring a leading `v`.
pub fn parse_version(text: &str) -> Option<Version> {
    let pattern = Regex::new(r"(\d+)\.(\d+)\.(\d+)").expect("valid version regex");
    let captures = pattern.captures(text)?;
    Some(Version {
        major: captures[1].parse().ok()?,
        minor: captures[2].parse().ok()?,
        patch: captures[3].parse().ok()?,
    })
}

pub fn format_version(version: &Version) -> String {
    format!("{}.{}.{}", version.major, version.minor, version.patch)
}

pub fn compare_versions(left: &Version, right: &Version) -> i32 {
    if left.major != right.major {
        return if left.major > right.major { 1 } else { -1 };
    }
    if left.minor != right.minor {
        return if left.minor > right.minor { 1 } else { -1 };
    }
    if left.patch != right.patch {
        return if left.patch > right.patch { 1 } else { -1 };
    }
    0
}

pub fn satisfies_range(version: &Version, range: &str) -> bool {
    range
        .split("||")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .any(|part| satisfies_all(version, part))
}

fn satisfies_all(version: &Version, part: &str) -> bool {
    let comparators: Vec<&str> = part
        .split_whitespace()
        .filter(|token| !token.is_empty())
        .collect();
    !comparators.is_empty()
        && comparators
            .iter()
            .all(|token| satisfies_comparator(version, token))
}

fn satisfies_comparator(version: &Version, token: &str) -> bool {
    let pattern = Regex::new(r"^(>=|<=|>|<|=|\^)?v?(\d+)(?:\.(\d+|x|X|\*))?(?:\.(\d+|x|X|\*))?$")
        .expect("valid comparator regex");
    let Some(captures) = pattern.captures(token) else {
        return false;
    };
    let operator = captures.get(1).map(|value| value.as_str()).unwrap_or("=");
    let major: u64 = captures[2].parse().unwrap_or(0);
    let minor_text = captures.get(3).map(|value| value.as_str());
    let patch_text = captures.get(4).map(|value| value.as_str());
    let is_wildcard = |value: Option<&str>| match value {
        None => true,
        Some(text) => matches!(text, "x" | "X" | "*"),
    };
    let any_minor = is_wildcard(minor_text);
    let any_patch = is_wildcard(patch_text);
    let lower = Version {
        major,
        minor: if any_minor {
            0
        } else {
            minor_text.unwrap().parse().unwrap_or(0)
        },
        patch: if any_patch {
            0
        } else {
            patch_text.unwrap().parse().unwrap_or(0)
        },
    };

    match operator {
        ">=" => compare_versions(version, &lower) >= 0,
        ">" => compare_versions(version, &lower) > 0,
        "<=" => compare_versions(version, &lower) <= 0,
        "<" => compare_versions(version, &lower) < 0,
        "^" => {
            if compare_versions(version, &lower) < 0 {
                return false;
            }
            let upper = if lower.major > 0 {
                Version {
                    major: lower.major + 1,
                    minor: 0,
                    patch: 0,
                }
            } else if lower.minor > 0 {
                Version {
                    major: 0,
                    minor: lower.minor + 1,
                    patch: 0,
                }
            } else {
                Version {
                    major: 0,
                    minor: 0,
                    patch: lower.patch + 1,
                }
            };
            compare_versions(version, &upper) < 0
        }
        _ => {
            if any_minor || any_patch {
                if version.major != lower.major {
                    return false;
                }
                if any_minor {
                    return true;
                }
                return version.minor == lower.minor;
            }
            compare_versions(version, &lower) == 0
        }
    }
}
