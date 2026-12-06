//! Shared PromQL fragments.

/// Joins node-exporter series with `node_uname_info` so alerts show the node name instead of
/// an `instance` IP:port.
pub(super) const WITH_NODENAME: &str = "\n* on (instance) group_left (nodename) node_uname_info";

/// Real filesystems only (skips tmpfs, overlay, squashfs, ...).
pub(super) const FS_FILTER: &str = r#"fstype=~"ext4|xfs|btrfs|zfs""#;

/// `1 - avail / size` per mountpoint, joined with the node name.
pub(super) fn fs_used_ratio() -> String {
    format!(
        "max by (instance, mountpoint) (1 - node_filesystem_avail_bytes{{{FS_FILTER}}} / node_filesystem_size_bytes{{{FS_FILTER}}}){WITH_NODENAME}"
    )
}
