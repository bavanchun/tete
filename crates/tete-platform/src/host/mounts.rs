//! Telling a disk of this computer from everything else that can be mounted.

/// Does a file system of this kind lie on a disk of this computer?
///
/// Network shares and programs that act as a drive are mounted like any other,
/// so only kinds that are known to be local count. `fuseblk` is left out: it is
/// used for local disks as well, but not only.
pub fn is_local(file_system: &str) -> bool {
    const LOCAL: [&str; 17] = [
        "apfs", "bcachefs", "btrfs", "exfat", "ext2", "ext3", "ext4", "f2fs", "hfs", "jfs", "msdos", "ntfs",
        "ntfs3", "reiserfs", "vfat", "xfs", "zfs",
    ];
    LOCAL.iter().any(|local| local.eq_ignore_ascii_case(file_system))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_file_systems_of_local_disks_count() {
        for name in ["ext4", "btrfs", "xfs", "apfs", "HFS"] {
            assert!(is_local(name), "{name}");
        }
        for name in
            ["nfs", "nfs4", "cifs", "smbfs", "fuse.sshfs", "fuse.rclone", "fuseblk", "9p", "tmpfs", ""]
        {
            assert!(!is_local(name), "{name}");
        }
    }
}
