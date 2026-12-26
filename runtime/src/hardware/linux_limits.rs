use super::{read_probe, MemoryScope};
use std::path::{Component, Path, PathBuf};

const ROOT: &str = "/sys/fs/cgroup";

/// The standard, root-mounted unified hierarchy. Nonstandard and legacy mounts
/// remain unknown instead of attributing another cgroup's limits to this process.
#[derive(Clone, Debug)]
pub(super) struct ScopePath(PathBuf);

impl ScopePath {
    pub(super) fn detect() -> Option<Self> {
        let mounts = read_probe("/proc/self/mountinfo", 256 * 1024)?;
        mounts
            .lines()
            .any(|line| {
                line.split_once(" - ").is_some_and(|(mount, fs)| {
                    let mut fields = mount.split_whitespace().skip(3);
                    fields.next() == Some("/")
                        && fields.next() == Some(ROOT)
                        && fs.split_whitespace().next() == Some("cgroup2")
                })
            })
            .then(|| Self(PathBuf::from(ROOT)))
    }

    pub(super) fn sample(&self) -> Option<MemoryScope> {
        let membership = read_probe("/proc/self/cgroup", 16 * 1024)?;
        let path = relative_membership(&membership)?;
        inspect_hierarchy(&self.0.join(path), &self.0, |path| read_probe(path, 128))
    }
}

fn relative_membership(contents: &str) -> Option<PathBuf> {
    let path = contents.lines().find_map(|line| line.strip_prefix("0::"))?;
    let relative = Path::new(path).strip_prefix("/").ok()?;
    if !relative
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
        || relative.components().count() > 64
    {
        return None;
    }
    Some(relative.to_owned())
}

fn inspect_hierarchy(
    member: &Path,
    root: &Path,
    read: impl Fn(&Path) -> Option<String>,
) -> Option<MemoryScope> {
    let mut observed = false;
    let mut limit_bytes = None::<u64>;
    let mut available_bytes = None::<u64>;
    let mut uncertain = false;
    for scope in member
        .ancestors()
        .take_while(|scope| scope.starts_with(root))
    {
        let Some(limit) = read(&scope.join("memory.max")) else {
            continue;
        };
        observed = true;
        if limit.trim() == "max" {
            continue;
        }
        let Ok(limit) = limit.trim().parse::<u64>() else {
            return None;
        };
        limit_bytes = Some(limit_bytes.map_or(limit, |old| old.min(limit)));
        if let Some(used) =
            read(&scope.join("memory.current")).and_then(|value| value.trim().parse::<u64>().ok())
        {
            let remaining = limit.saturating_sub(used);
            available_bytes = Some(available_bytes.map_or(remaining, |old| old.min(remaining)));
        } else {
            uncertain = true;
        }
    }
    observed.then_some(MemoryScope {
        limit_bytes,
        available_bytes: if uncertain { None } else { available_bytes },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hierarchy_uses_both_child_and_parent_pressure() {
        let get = |path: &Path| match path.to_str()? {
            "/scope/child/memory.max" => Some("100".to_owned()),
            "/scope/child/memory.current" => Some("70".to_owned()),
            "/scope/memory.max" => Some("200".to_owned()),
            "/scope/memory.current" => Some("195".to_owned()),
            _ => None,
        };
        let result =
            inspect_hierarchy(Path::new("/scope/child"), Path::new("/scope"), get).unwrap();
        assert_eq!(result.limit_bytes, Some(100));
        assert_eq!(result.available_bytes, Some(5));
        let unobserved_current =
            |path: &Path| (path.file_name()?.to_str()? == "memory.max").then(|| "100".to_owned());
        let result = inspect_hierarchy(
            Path::new("/scope/child"),
            Path::new("/scope"),
            unobserved_current,
        )
        .unwrap();
        assert_eq!(result.available_bytes, None);
    }

    #[test]
    fn scope_parser_never_traverses_and_preserves_empty_scope() {
        assert_eq!(
            relative_membership("0::/jobs/app"),
            Some(PathBuf::from("jobs/app"))
        );
        assert_eq!(relative_membership("0::/"), Some(PathBuf::new()));
        assert_eq!(relative_membership("0::/../other"), None);
        assert_eq!(relative_membership("2:memory:/jobs/app"), None);
    }
}
