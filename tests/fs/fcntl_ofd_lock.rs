use rustix::fs::{fcntl_ofd_lock, fcntl_ofd_lock_conflicts, open, FlockOperation, Mode, OFlags};
use rustix::io::{dup, Errno};

#[test]
fn test_fcntl_ofd_lock() {
    use FlockOperation::*;

    let tmp = tempfile::NamedTempFile::new().unwrap();
    let f = open(tmp.path(), OFlags::RDWR, Mode::empty()).unwrap();
    let g = open(tmp.path(), OFlags::RDWR, Mode::empty()).unwrap();

    // Two open file descriptions exclude each other, even in one process.
    match fcntl_ofd_lock(&f, NonBlockingLockExclusive, 10, 10) {
        // Linux < 3.15.
        Err(Errno::INVAL) => return,
        result => result.unwrap(),
    }
    assert_eq!(
        fcntl_ofd_lock(&g, NonBlockingLockExclusive, 19, 1),
        Err(Errno::AGAIN)
    );
    assert_eq!(
        fcntl_ofd_lock(&g, NonBlockingLockShared, 0, 0),
        Err(Errno::AGAIN)
    );
    assert_eq!(fcntl_ofd_lock_conflicts(&g, LockShared, 19, 1), Ok(true));
    assert_eq!(
        fcntl_ofd_lock_conflicts(&f, LockExclusive, 19, 1),
        Ok(false)
    );

    // Only the given range is locked.
    assert_eq!(
        fcntl_ofd_lock_conflicts(&g, LockExclusive, 20, 0),
        Ok(false)
    );
    fcntl_ofd_lock(&g, LockExclusive, 20, 0).unwrap();
    fcntl_ofd_lock(&g, LockExclusive, 0, 10).unwrap();

    // Closing another file descriptor for the file doesn't release the lock.
    drop(dup(&f).unwrap());
    drop(open(tmp.path(), OFlags::RDWR, Mode::empty()).unwrap());
    assert_eq!(fcntl_ofd_lock_conflicts(&g, LockShared, 10, 10), Ok(true));

    // Shared locks don't exclude each other.
    fcntl_ofd_lock(&f, LockShared, 10, 10).unwrap();
    fcntl_ofd_lock(&g, NonBlockingLockShared, 10, 10).unwrap();
    assert_eq!(
        fcntl_ofd_lock_conflicts(&g, LockExclusive, 10, 10),
        Ok(true)
    );

    // Closing the last file descriptor does release it, and so does unlocking.
    drop(f);
    fcntl_ofd_lock(&g, NonBlockingLockExclusive, 0, 0).unwrap();
    fcntl_ofd_lock(&g, Unlock, 0, 0).unwrap();
    let h = open(tmp.path(), OFlags::RDWR, Mode::empty()).unwrap();
    assert_eq!(fcntl_ofd_lock_conflicts(&h, LockExclusive, 0, 0), Ok(false));
}

#[test]
fn test_fcntl_ofd_lock_large_offsets() {
    use FlockOperation::*;

    let tmp = tempfile::NamedTempFile::new().unwrap();
    let f = open(tmp.path(), OFlags::RDWR, Mode::empty()).unwrap();
    let g = open(tmp.path(), OFlags::RDWR, Mode::empty()).unwrap();

    // Offsets aren't truncated to 32 bits.
    let start = (1 << 32) + 5;
    match fcntl_ofd_lock(&f, NonBlockingLockExclusive, start, 1) {
        // Linux < 3.15.
        Err(Errno::INVAL) => return,
        result => result.unwrap(),
    }
    assert_eq!(fcntl_ofd_lock_conflicts(&g, LockShared, 5, 1), Ok(false));
    assert_eq!(fcntl_ofd_lock_conflicts(&g, LockShared, start, 1), Ok(true));

    let too_large = i64::MAX as u64 + 1;
    for (start, len) in [(too_large, 1), (0, too_large)] {
        assert_eq!(
            fcntl_ofd_lock(&f, NonBlockingLockExclusive, start, len),
            Err(Errno::INVAL)
        );
        assert_eq!(
            fcntl_ofd_lock_conflicts(&f, LockExclusive, start, len),
            Err(Errno::INVAL)
        );
    }
    assert_eq!(
        fcntl_ofd_lock_conflicts(&f, Unlock, 0, 0),
        Err(Errno::INVAL)
    );
}
